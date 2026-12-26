//! What Mini says in the window's dialogue box.
use crate::icon::Mood;

/// What she says when a newer build is out.
pub fn update_ready(version: &str) -> String {
    format!("Ooh, version {version} is here! Press Install Update and I'll change into it.")
}

const CHRISTMAS: &str = "Merry Christmas! I'd wear the hat, but my ears have opinions.";
const NEW_YEAR: &str = "Happy New Year! Same disguise, brand new me.";
const VALENTINE: &str = "Happy Valentine's Day. I encrypted you a card. You can't read it.";
const HALLOWEEN: &str = "Boo! Don't worry, the trackers can't see us either.";
const LATE: &str = "It's very late... I'll keep watch, but you should sleep.";
const LONG: &str = "Four hours and counting. Stretch your legs, I've got the door.";

/// Something worth remarking on just now, and a name for it so that she only
/// says it once. `hours` is how long the current connection has been up.
pub fn occasion(month: u32, day: u32, hour: u32, hours: u64) -> Option<(&'static str, &'static str)> {
    match (month, day) {
        (12, 24..=26) => Some(("christmas", CHRISTMAS)),
        (12, 31) | (1, 1) => Some(("new year", NEW_YEAR)),
        (2, 14) => Some(("valentine", VALENTINE)),
        (10, 31) => Some(("halloween", HALLOWEEN)),
        _ if hours >= 4 => Some(("long", LONG)),
        _ if hour < 4 => Some(("late", LATE)),
        _ => None,
    }
}

pub fn lines(mood: Mood) -> &'static [&'static str] {
    match mood {
        Mood::Off => &[
            "Psst... we're out in the open and everyone can see us. Shall I hide us?",
            "Um... your IP is showing. This is so embarrassing!",
            "No disguise today? Bold. Very bold. I'm sweating.",
            "Your provider is taking notes. Just saying...",
            "One little click and we vanish. Pretty please?",
            "I don't like it out here. Can we go somewhere safe?",
        ],
        Mood::Busy => &[
            "Guardian mode... GO! Hold on, the squad is gearing up.",
            "Jacket, sparkles, encryption... almost there!",
            "Zipping up... no peeking!",
            "Putting on our disguise. One sec!",
            "Ears up, paws ready... tunnel time!",
        ],
        Mood::Checking => &["Disguise on! Let me check that the road is clear...", "Peeking outside... hang on a moment."],
        Mood::Secured => &[
            "Poof! We're invisible. Go do your thing, I've got the door.",
            "All safe. Nobody is following us. I checked twice.",
            "Disguise holding! You may browse, my liege.",
            "They're looking for you somewhere else entirely. Hehe.",
            "Guardian on duty. You relax.",
            "Encrypted and fabulous.",
        ],
        Mood::Retry => &[
            "Hey! We lost the tunnel. I'm getting it back, stay behind me!",
            "Something knocked us off. Trying again...",
            "Hold my hand, I'm finding another way in.",
        ],
        Mood::NoNet => &[
            "I'm in, but nothing is getting through... sniff.",
            "The tunnel is there but it's so quiet... hello?",
            "I knocked and knocked. No internet answered.",
            "Everything's stuck... can we try another place?",
        ],
    }
}

pub const PATTED: &[&str] = &[
    "Ehehe... head pats. I'll take it.",
    "Mm... a little to the left.",
    "Guardian recharged. Thank you!",
    "Okay, one more. For morale.",
];

pub const EAR_RUBS: &[&str] = &[
    "Prrr... gentle is allowed.",
    "Nya... right behind the ear.",
    "My ears are sensitive, you know...",
];

pub const CHIN_RUBS: &[&str] = &[
    "Purrrr...",
    "Hehe, under the chin? That's cheating.",
    "I am not a cat. Prrr. Mostly.",
];

pub const CHEEK_RUBS: &[&str] = &[
    "A-are you stroking my cheek?",
    "So warm... don't stop yet.",
    "My face is heating up, you know.",
];

pub const COMFORTED: &[&str] = &[
    "That helps... can we connect now?",
    "Thank you. I'm still a bit scared.",
    "You're kind. Please hide us soon?",
];

pub const STARTLED: &[&str] = &[
    "Wah! I wasn't sleeping!",
    "Huh?! I was watching the tunnel!",
    "Five more min... oh! It's you.",
];

pub const CROWN: &[&str] = &[
    "Ow. That was a tap, not a pat.",
    "Rub, don't knock!",
    "Is anybody home? Yes. Me.",
];

pub const EARS: &[&str] = &[
    "Nya! Not the ears!",
    "Eep! Warn a girl first.",
    "My ears are not buttons!",
];

pub const RIBBONS: &[&str] = &[
    "Regulation encryption-blue. Nice, right?",
    "Careful, I tied that myself.",
    "You like the ribbons? I knew it.",
];

pub const HAIR: &[&str] = &[
    "Hey, I just brushed that.",
    "Pulling twin tails is a war crime.",
    "It's soft. You may admire it.",
];

pub const EYES: &[&str] = &[
    "Careful! I watch the door with those.",
    "Ah! Poking eyes is off limits.",
    "Blink... blink... still here.",
];

pub const NOSE: &[&str] = &[
    "Boop received. Boop encrypted.",
    "Boop!",
    "My nose logs nothing.",
];

pub const CHEEKS: &[&str] = &[
    "Mmf. My cheeks aren't a button.",
    "Squishy? N-no comment.",
    "Hey! That's my serious face.",
];

pub const MOUTH: &[&str] = &[
    "Eh?! I'm not a snack dispenser.",
    "Careful, I bite. Gently.",
    "Mmph! I was talking!",
];

pub const PAWS: &[&str] = &[
    "You're holding my paw? ...Thank you.",
    "High five! ...Low five?",
    "Paws are for protecting, not poking.",
];

pub const ZIP: &[&str] = &[
    "Zipped all the way. Very secure.",
    "Hey, the zipper stays up!",
    "Comfiest jacket in the squad.",
];

pub const CABLE: &[&str] = &[
    "That's the cable! It's not plugged in!",
    "No internet in there. I checked.",
    "Wiggling it won't fix it... will it?",
];

pub const BODY: &[&str] = &[
    "Reporting for duty!",
    "Yes? Your guardian is listening.",
    "Hehe, what is it?",
];

pub const ANNOYED: &[&str] = &[
    "Hey! Stop poking, I'm on duty!",
    "Mou... that's enough poking.",
    "I am a serious security professional!",
    "Poke me again and I tell the Bouncer.",
];

/// Waking up happens without a word.
pub const SILENT: &[&str] = &[];

/// An index below `n`, different from `last` when there is a choice.
pub fn other(n: usize, last: Option<usize>, seed: usize) -> usize {
    match last {
        Some(l) if n > 1 => (l + 1 + seed % (n - 1)) % n,
        _ => seed % n.max(1),
    }
}

/// Everything she can say.
#[cfg(test)]
pub fn all() -> impl Iterator<Item = &'static str> {
    let moods = [Mood::Off, Mood::Busy, Mood::Checking, Mood::Secured, Mood::Retry, Mood::NoNet];
    moods.into_iter().flat_map(|m| lines(m).iter()).chain([PATTED, EAR_RUBS, CHIN_RUBS, CHEEK_RUBS, COMFORTED, STARTLED, CROWN, EARS, RIBBONS, HAIR, EYES, NOSE, CHEEKS, MOUTH, PAWS, ZIP, CABLE, BODY, ANNOYED].into_iter().flat_map(|g| g.iter())).copied().chain([CHRISTMAS, NEW_YEAR, VALENTINE, HALLOWEEN, LATE, LONG])
}

/// A line for this mood, different from `last` when there is a choice.
pub fn pick(mood: Mood, last: Option<usize>, seed: usize) -> usize {
    other(lines(mood).len(), last, seed)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Mood; 6] = [Mood::Off, Mood::Busy, Mood::Checking, Mood::Secured, Mood::Retry, Mood::NoNet];

    #[test]
    fn lines_fit_the_box() {
        // Three rows of about 45 letters.
        for m in ALL {
            assert!(!lines(m).is_empty());
            for l in lines(m) {
                assert!(l.len() <= 90, "{l}");
            }
        }
    }

    #[test]
    fn no_line_twice_running() {
        for m in ALL {
            for last in 0..lines(m).len() {
                for seed in 0..20 {
                    let next = pick(m, Some(last), seed);
                    assert!(next < lines(m).len() && next != last);
                }
            }
        }
    }
}
