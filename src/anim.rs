//! Mini's movement. Her drawing is only moved, tilted and stretched as a whole, sampled
//! smoothly into a frame the size of the stage; no line of it is ever changed.
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
use std::f32::consts::TAU;

/// The share of the stage she fills, leaving room to move.
pub const FIT: f32 = 0.96;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Motion {
    pub dx: f32,
    pub dy: f32,
    /// Radians, about the pivot.
    pub tilt: f32,
    pub sx: f32,
    pub sy: f32,
    pub alpha: f32,
}

fn wave(t: f32, period: f32) -> f32 {
    (t * TAU / period).sin()
}

/// Poses: 1 transform, 4 doze-reader and 5 plumber are busts standing on the floor;
/// 2 peace, 3 jump and 6 laugh are in the air; 0 stands.
/// `t` is seconds, `since` the seconds in this pose, `hop` the seconds since a click.
pub fn motion(pose: i32, asleep: bool, t: f32, since: f32, hop: f32) -> Motion {
    let mut m = Motion { dx: 0.0, dy: 0.0, tilt: 0.0, sx: 1.0, sy: 1.0, alpha: 1.0 };
    match pose {
        _ if asleep || pose == 4 => {
            // Nodding off: a slow lean, then a slow return.
            let nod = 0.5 - 0.5 * (t * TAU / 6.0).cos();
            m.tilt = 0.045 * nod * nod;
            m.sy = 1.0 + 0.010 * wave(t, 5.0);
        }
        2 | 3 | 6 => {
            m.dx = 6.0 * wave(t, 5.3);
            m.dy = 10.0 * wave(t, 3.1);
            m.tilt = 0.040 * wave(t + 0.7, 4.2);
        }
        1 | 5 => {
            m.tilt = 0.030 * wave(t, 3.4);
            m.sy = 1.0 + 0.012 * wave(t, 2.1);
        }
        _ => {
            m.tilt = 0.018 * wave(t, 4.8);
            m.sy = 1.0 + 0.009 * wave(t, 3.6);
        }
    }
    // A new pose slides up into place with a small overshoot.
    if since < 0.5 {
        let p = since / 0.5 - 1.0;
        let ease = 1.0 + 2.7 * p * p * p + 1.7 * p * p;
        m.dy += 46.0 * (1.0 - ease);
        m.alpha = (since / 0.25).min(1.0);
    }
    // Clicked: crouch, spring up, land.
    if hop < 0.6 {
        if hop < 0.1 {
            m.sy *= 1.0 - 0.06 * (hop / 0.1);
        } else {
            let p = (hop - 0.1) / 0.5;
            m.dy -= 30.0 * 4.0 * p * (1.0 - p);
            m.sy *= 1.0 + 0.05 * (p * TAU).cos() * (1.0 - p) - 0.11 * (1.0 - p).powi(6);
        }
    }
    m.sx = 2.0 - m.sy.clamp(0.9, 1.1);
    m
}

/// Draws `art` (premultiplied) into a `w` x `h` frame: fitted, centred (or on the floor
/// for a bust), then moved. `px` is the screen's pixels per logical pixel.
pub fn render(art: &SharedPixelBuffer<Rgba8Pixel>, w: u32, h: u32, px: f32, bust: bool, m: Motion) -> Image {
    let mut out = SharedPixelBuffer::<Rgba8Pixel>::new(w.max(1), h.max(1));
    let (aw, ah) = (art.width() as i32, art.height() as i32);
    let k = FIT * (w as f32 / aw as f32).min(h as f32 / ah as f32);
    let (dw, dh) = (aw as f32 * k, ah as f32 * k);
    // Busts sit just under the floor, so a lean never shows where they were cut.
    let top = if bust { h as f32 - dh + 8.0 * px } else { (h as f32 - dh) / 2.0 };
    // She leans and stretches from her feet; in the air, from her middle.
    let (cx, cy) = (w as f32 / 2.0, if bust { top + dh } else { top + dh * 0.75 });
    let (sin, cos) = m.tilt.sin_cos();
    let source = art.as_slice();
    let at = |x: i32, y: i32| -> [u8; 4] {
        if x < 0 || y < 0 || x >= aw || y >= ah {
            return [0; 4];
        }
        let p = source[(y * aw + x) as usize];
        [p.r, p.g, p.b, p.a]
    };
    let alpha = (m.alpha.clamp(0.0, 1.0) * 256.0) as u32;
    let width = w.max(1) as usize;
    for (row, line) in out.make_mut_slice().chunks_mut(width).enumerate() {
        let y = row as f32 + 0.5 - cy - m.dy * px;
        for (col, pixel) in line.iter_mut().enumerate() {
            // Back from the frame to the drawing: undo the move, the tilt and the stretch.
            let x = col as f32 + 0.5 - cx - m.dx * px;
            let ux = (x * cos + y * sin) / m.sx + cx;
            let uy = (y * cos - x * sin) / m.sy + cy;
            let sx = (ux - (w as f32 - dw) / 2.0) / k - 0.5;
            let sy = (uy - top) / k - 0.5;
            if sx <= -1.0 || sy <= -1.0 || sx >= aw as f32 || sy >= ah as f32 {
                continue;
            }
            let (x0, y0) = (sx.floor() as i32, sy.floor() as i32);
            let (fx, fy) = (((sx - x0 as f32) * 256.0) as u32, ((sy - y0 as f32) * 256.0) as u32);
            let (a, b, c, d) = (at(x0, y0), at(x0 + 1, y0), at(x0, y0 + 1), at(x0 + 1, y0 + 1));
            if a[3] | b[3] | c[3] | d[3] == 0 {
                continue;
            }
            let mix = |i: usize| {
                let above = a[i] as u32 * (256 - fx) + b[i] as u32 * fx;
                let below = c[i] as u32 * (256 - fx) + d[i] as u32 * fx;
                ((((above * (256 - fy) + below * fy) >> 16) * alpha) >> 8) as u8
            };
            *pixel = Rgba8Pixel { r: mix(0), g: mix(1), b: mix(2), a: mix(3) };
        }
    }
    Image::from_rgba8_premultiplied(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn she_keeps_moving_and_stays_near_home() {
        for pose in 0..7 {
            let still = motion(pose, false, 10.0, 10.0, 10.0);
            assert_ne!(still, motion(pose, false, 11.0, 11.0, 11.0));
            for n in 0..400 {
                let m = motion(pose, false, n as f32 * 0.05, 10.0, 10.0);
                assert!(m.dx.abs() <= 6.0 && m.dy.abs() <= 10.0 && m.tilt.abs() < 0.05 && m.alpha == 1.0);
            }
        }
        assert!(motion(0, false, 1.0, 1.0, 0.35).dy < -25.0);
    }

    #[test]
    fn a_frame_holds_the_drawing_unaltered_when_still() {
        let mut art = SharedPixelBuffer::<Rgba8Pixel>::new(10, 10);
        art.make_mut_slice().fill(Rgba8Pixel { r: 90, g: 100, b: 110, a: 200 });
        let still = Motion { dx: 0.0, dy: 0.0, tilt: 0.0, sx: 1.0, sy: 1.0, alpha: 1.0 };
        let frame = render(&art, 200, 100, 1.0, false, still).to_rgba8_premultiplied().unwrap();
        assert_eq!(frame.as_slice()[50 * 200 + 100], Rgba8Pixel { r: 90, g: 100, b: 110, a: 200 });
        assert_eq!(frame.as_slice()[0].a, 0);
    }
}
