//! Her speech bubble on Wayland: a small layer surface under the bar's tray,
//! drawn by the same code as on Windows. Needs wlr-layer-shell (Hyprland,
//! Sway, KDE); elsewhere `start` returns None.
use crate::{bubble::{pick, render, H, W}, icon::Mood};
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState},
    delegate_registry,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{pointer::{PointerEvent, PointerEventKind, PointerHandler}, Capability, SeatHandler, SeatState},
    shell::{wlr_layer::{Anchor, Layer, LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure}, WaylandSurface},
    shm::{slot::SlotPool, Shm, ShmHandler},
};
use std::{io::{Read, Write}, os::{fd::AsRawFd, unix::net::UnixStream}, sync::mpsc, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};
use wayland_client::{globals::registry_queue_init, protocol::{wl_output, wl_pointer, wl_seat, wl_shm, wl_surface}, Connection, EventQueue, QueueHandle};

const FRAME: Duration = Duration::from_millis(60);
/// How long the good-news bubble stays. Bad news stays until it changes.
const LINGER_MS: u64 = 8000;
/// Where the tail points, near the right where the tray sits.
const TAIL_X: i32 = W as i32 - 70;

#[derive(Clone, Copy)]
pub enum Click {
    Open,
    Connect,
}

enum Order {
    Mood(Mood),
    News,
    Quiet(bool),
}

pub struct Bubble {
    orders: mpsc::Sender<Order>,
    wake: UnixStream,
}

impl Bubble {
    pub fn start(clicked: impl Fn(Click) + Send + 'static) -> Option<Bubble> {
        let (orders, inbox) = mpsc::channel();
        let (ready, started) = mpsc::channel();
        let (wake, woken) = UnixStream::pair().ok()?;
        woken.set_nonblocking(true).ok()?;
        std::thread::spawn(move || match State::new(Box::new(clicked)) {
            Some((mut state, mut queue)) => {
                let _ = ready.send(true);
                state.run(&mut queue, &inbox, woken);
            }
            None => {
                let _ = ready.send(false);
            }
        });
        started.recv_timeout(Duration::from_secs(3)).unwrap_or(false).then_some(Bubble { orders, wake })
    }

    fn order(&self, order: Order) {
        if self.orders.send(order).is_ok() {
            let _ = (&self.wake).write_all(&[0]);
        }
    }
    pub fn mood(&self, mood: Mood) {
        self.order(Order::Mood(mood));
    }
    /// Show the update news now, and again after later good news until clicked.
    pub fn news(&self) {
        self.order(Order::News);
    }
    pub fn quiet(&self, on: bool) {
        self.order(Order::Quiet(on));
    }
}

/// What is being said, and since when.
struct Saying {
    mood: Mood,
    news: bool,
    line: usize,
    since: Instant,
}

struct State {
    registry: RegistryState,
    seats: SeatState,
    outputs: OutputState,
    compositor: CompositorState,
    shell: LayerShell,
    shm: Shm,
    pool: SlotPool,
    pointer: Option<wl_pointer::WlPointer>,
    /// The surface while she's visible, and whether it can be drawn on yet.
    surface: Option<(LayerSurface, bool)>,
    drawn: Vec<u8>,
    scale: i32,
    saying: Option<Saying>,
    /// Dismissed, or done lingering: stay hidden until there's something new.
    done: bool,
    pending_news: bool,
    quiet: bool,
    said: Vec<(Mood, usize)>,
    clicked: Box<dyn Fn(Click) + Send>,
}

impl State {
    fn new(clicked: Box<dyn Fn(Click) + Send>) -> Option<(State, EventQueue<State>)> {
        let conn = Connection::connect_to_env().ok()?;
        let (globals, queue) = registry_queue_init(&conn).ok()?;
        let qh = queue.handle();
        let shm = Shm::bind(&globals, &qh).ok()?;
        let state = State {
            registry: RegistryState::new(&globals),
            seats: SeatState::new(&globals, &qh),
            outputs: OutputState::new(&globals, &qh),
            compositor: CompositorState::bind(&globals, &qh).ok()?,
            shell: LayerShell::bind(&globals, &qh).ok()?,
            pool: SlotPool::new(W * H * 4, &shm).ok()?,
            shm,
            pointer: None,
            surface: None,
            drawn: Vec::new(),
            scale: 1,
            saying: None,
            done: false,
            pending_news: false,
            quiet: false,
            said: Vec::new(),
            clicked,
        };
        Some((state, queue))
    }

    /// Until the app drops its end or the compositor goes away.
    fn run(&mut self, queue: &mut EventQueue<State>, inbox: &mpsc::Receiver<Order>, mut woken: UnixStream) {
        let qh = queue.handle();
        loop {
            loop {
                match inbox.try_recv() {
                    Ok(order) => self.obey(order),
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => return,
                }
            }
            self.tick(&qh);
            if queue.dispatch_pending(self).is_err() || queue.flush().is_err() {
                return;
            }
            let Some(guard) = queue.prepare_read() else { continue };
            // Sleep until something happens; wake for frames only while there
            // is something to animate or wait for.
            let wait = if self.wants_frames() { FRAME.as_millis() as i32 } else { -1 };
            let fd = |fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
            let mut fds = [fd(guard.connection_fd().as_raw_fd()), fd(woken.as_raw_fd())];
            // SAFETY: two valid pollfds that outlive the call.
            unsafe { libc::poll(fds.as_mut_ptr(), 2, wait) };
            if fds[0].revents != 0 {
                if guard.read().is_err() {
                    return;
                }
            } else {
                drop(guard);
            }
            if fds[1].revents != 0 {
                let mut bytes = [0; 64];
                if matches!(woken.read(&mut bytes), Ok(0)) {
                    return;
                }
            }
        }
    }

    fn wants_frames(&self) -> bool {
        !self.quiet && !self.done && self.saying.as_ref().is_some_and(|s| s.news || !matches!(s.mood, Mood::Busy | Mood::Checking))
    }

    fn obey(&mut self, order: Order) {
        match order {
            Order::Mood(mood) => {
                if self.saying.as_ref().is_some_and(|s| !s.news && s.mood == mood) {
                    return;
                }
                // The news stays up while the mood underneath is unchanged.
                if self.saying.as_ref().is_some_and(|s| s.news && s.mood == mood) {
                    return;
                }
                let line = self.choose(mood);
                self.say(Saying { mood, news: false, line, since: Instant::now() });
            }
            Order::News => {
                self.pending_news = true;
                self.show_news();
            }
            Order::Quiet(on) => {
                self.quiet = on;
                if on {
                    self.surface = None;
                }
            }
        }
    }

    fn say(&mut self, saying: Saying) {
        self.saying = Some(saying);
        self.done = false;
        self.surface = None;
    }

    fn show_news(&mut self) {
        let mood = self.saying.as_ref().map_or(Mood::Off, |s| s.mood);
        self.say(Saying { mood, news: true, line: 0, since: Instant::now() });
    }

    fn choose(&mut self, mood: Mood) -> usize {
        let seed = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| (d.as_nanos() / 100) as usize);
        let i = self.said.iter().position(|s| s.0 == mood);
        let line = pick(mood, i.map(|i| self.said[i].1), seed);
        match i {
            Some(i) => self.said[i].1 = line,
            None => self.said.push((mood, line)),
        }
        line
    }

    /// Show, hide or redraw, according to how long she's been saying it.
    fn tick(&mut self, qh: &QueueHandle<Self>) {
        if !self.wants_frames() {
            self.surface = None;
            return;
        }
        let Some((mood, news, since)) = self.saying.as_ref().map(|s| (s.mood, s.news, s.since)) else { return };
        // States that flash past (start-up, reconnects) stay quiet.
        let delay = if !news && matches!(mood, Mood::Off | Mood::Retry) { 1500 } else { 300 };
        let Some(age) = (since.elapsed().as_millis() as u64).checked_sub(delay) else { return };
        if !news && mood == Mood::Secured && age > LINGER_MS {
            self.surface = None;
            self.done = true;
            // Good news is over, so she can mention the other.
            if self.pending_news {
                self.show_news();
            }
            return;
        }
        match &self.surface {
            None => self.open(qh),
            Some((_, true)) => self.draw(age),
            Some(_) => {}
        }
    }

    fn open(&mut self, qh: &QueueHandle<Self>) {
        let surface = self.compositor.create_surface(qh);
        // The top layer, so full-screen games and videos cover her.
        let layer = self.shell.create_layer_surface(qh, surface, Layer::Top, Some("mininord-bubble"), None);
        layer.set_anchor(Anchor::TOP | Anchor::RIGHT);
        layer.set_margin(0, 8, 0, 0);
        layer.set_size(W as u32, H as u32);
        layer.commit();
        self.drawn.clear();
        self.surface = Some((layer, false));
    }

    fn draw(&mut self, age: u64) {
        let Some((layer, _)) = &self.surface else { return };
        let Some(s) = &self.saying else { return };
        // Drawn at the screen's own size, so the lettering stays sharp.
        let k = self.scale.max(1) as usize;
        let art = render(s.mood, s.news, s.line, age, TAIL_X, true, k);
        if art == self.drawn {
            return;
        }
        let (w, h) = (W * k, H * k);
        let Ok((buffer, canvas)) = self.pool.create_buffer(w as i32, h as i32, w as i32 * 4, wl_shm::Format::Argb8888) else { return };
        for (i, px) in canvas.as_chunks_mut::<4>().0.iter_mut().take(w * h).enumerate() {
            let s = i * 4;
            // Premultiplied BGRA; alpha is only ever 0 or 255.
            px.copy_from_slice(&if art[s + 3] == 0 { [0; 4] } else { [art[s + 2], art[s + 1], art[s], 255] });
        }
        let surface = layer.wl_surface();
        surface.set_buffer_scale(k as i32);
        if buffer.attach_to(surface).is_err() {
            return;
        }
        surface.damage_buffer(0, 0, w as i32, h as i32);
        layer.commit();
        self.drawn = art;
    }

    fn click(&mut self) {
        let Some((mood, news)) = self.saying.as_ref().map(|s| (s.mood, s.news)) else { return };
        if news {
            self.pending_news = false;
            (self.clicked)(Click::Open);
        } else if matches!(mood, Mood::Off | Mood::Retry) {
            // Stays up until the mood changes.
            (self.clicked)(Click::Connect);
            return;
        } else {
            (self.clicked)(Click::Open);
        }
        self.done = true;
        self.surface = None;
    }
}

impl LayerShellHandler for State {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface) {
        // The monitor went away; a new surface goes wherever there's one.
        self.surface = None;
    }
    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface, _: LayerSurfaceConfigure, _: u32) {
        if let Some((mine, ready)) = &mut self.surface {
            if mine.wl_surface() == layer.wl_surface() {
                *ready = true;
                self.drawn.clear();
            }
        }
    }
}

impl CompositorHandler for State {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, factor: i32) {
        self.scale = factor;
        self.drawn.clear();
    }
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {}
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
}

impl OutputHandler for State {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl SeatHandler for State {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat, capability: Capability) {
        if capability == Capability::Pointer && self.pointer.is_none() {
            self.pointer = self.seats.get_pointer(qh, &seat).ok();
        }
    }
    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat, capability: Capability) {
        if capability == Capability::Pointer {
            if let Some(p) = self.pointer.take() {
                p.release();
            }
        }
    }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl PointerHandler for State {
    fn pointer_frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_pointer::WlPointer, events: &[PointerEvent]) {
        let left = 0x110;
        if events.iter().any(|e| matches!(e.kind, PointerEventKind::Release { button, .. } if button == left)) {
            self.click();
        }
    }
}

impl ShmHandler for State {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

delegate_registry!(State);

impl ProvidesRegistryState for State {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState, SeatState];
}

smithay_client_toolkit::delegate_dispatch2!(State);
