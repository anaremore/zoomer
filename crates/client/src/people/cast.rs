//! The ready-made drivers. What they say is in `lines.txt`, under their key.

use std::sync::LazyLock;

use super::Character;

pub struct Persona {
    /// Used in the settings file and in `lines.txt`.
    pub key: &'static str,
    pub name: &'static str,
    pub attitude: &'static str,
    /// The shape of their face, and their eyes with the color.
    pub shape: &'static str,
    pub eyes: (&'static str, &'static str),
    /// The rest, in the same form as in the settings file.
    look: &'static str,
}

/// Only add new ones at the end: their place in the list is what is sent to others.
pub const CAST: [Persona; 7] = [
    Persona {
        key: "prescott",
        name: "Prescott Vane",
        attitude: "Has never lost a round he was allowed to score.",
        shape: "weathered",
        eyes: ("sleepy", "gray"),
        look: "body=round; skin=rosy:porcelain; hair=horseshoe:silver; face=moustache:silver; \
               hat=visor:cream/teal; top=argyle:pine/amber; bottoms=plus_fours:tan/cream; \
               shoes=golf:cream/brown; gloves=golf:cream; celebration=slow_clap",
    },
    Persona {
        key: "gus",
        name: "Sunny Sprinkles",
        attitude: "Loves ice cream. Hates everyone. Never stops smiling.",
        shape: "long",
        eyes: ("awake", "brown"),
        look: "body=regular; skin=plain:honey; hair=short:brown; face=handlebar:brown; \
               hat=paper:cream/mint; top=scoop:cream/mint; bottoms=chinos:cream/teal; \
               shoes=trainers:mint/cream; gloves=rubber:amber; celebration=sprinkler",
    },
    Persona {
        key: "inga",
        name: "Inga Bolt",
        attitude: "Road safety inspector. Strictly off duty.",
        shape: "jaw",
        eyes: ("squint", "green"),
        look: "body=broad; skin=freckles:peach; hair=ponytail:rust; face=scowl:rust; \
               hat=hard_hat:amber/cream; top=hi_vis:orange/navy; bottoms=chinos:navy/ink; \
               shoes=boots:tan/ink; celebration=fist_pump",
    },
    Persona {
        key: "roxy",
        name: "Roxy Marlow",
        attitude: "Stunt driver. Every crash was on purpose.",
        shape: "heart",
        eyes: ("lashes", "brown"),
        look: "body=tall; skin=plain:umber; hair=curls:ink; glasses=aviators:ink/amber; \
               top=tuxedo:plum/cream; bottoms=chinos:ink/amber; shoes=boots:black/amber; \
               gloves=driving:brown; celebration=bow",
    },
    Persona {
        key: "doug",
        name: "King Doug",
        attitude: "Crowned himself at a gas station. Rules the fast lane.",
        shape: "round",
        eyes: ("easy", "brown"),
        look: "body=round; skin=plain:copper; hair=mullet:brown; face=beard:brown; \
               hat=crown:amber/teal; top=polo:plum/amber; bottoms=shorts:lilac/amber; \
               shoes=flippers:amber; celebration=aeroplane",
    },
    Persona {
        key: "skip",
        name: "Skip Holloway",
        attitude: "Lost since Tuesday. Having a lovely time.",
        shape: "round",
        eyes: ("smiling", "dark"),
        look: "body=compact; skin=sun_cream:chestnut; hair=short:ink; hat=bucket:amber/teal; \
               glasses=sunglasses:ink/teal; top=hawaiian:teal/amber; bottoms=shorts:tan/cream; \
               shoes=sandals:brown/cream; celebration=sprinkler",
    },
    Persona {
        key: "woolly",
        name: "Gus Woolly",
        attitude: "Handmade. Wears his wool hat to the beach.",
        shape: "round",
        eyes: ("awake", "blue"),
        look: "body=lanky; skin=felt:peach; hair=nape:brown; face=curly:brown/silver; \
               hat=beanie:moss; glasses=clear:frost; top=tee:charcoal; bottoms=turn_ups:drab; \
               shoes=runners:frost/orange; celebration=chicken",
    },
];

/// How one of them looks before anybody changes their clothes.
pub fn look(who: usize) -> Character {
    static LOOKS: LazyLock<Vec<Character>> = LazyLock::new(|| {
        let read = |(i, p): (usize, &Persona)| Character {
            voice: i as u8,
            ..Character::from_text(p.look)
        }.with_own_face();
        CAST.iter().enumerate().map(read).collect()
    });
    LOOKS[who.min(CAST.len() - 1)]
}

/// Which of them this is, unless their clothes have been changed.
pub fn ready_made(it: &Character) -> Option<usize> {
    (look(it.voice as usize) == *it).then_some(it.voice as usize)
}
