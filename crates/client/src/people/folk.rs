//! People who come to a meet to be seen there: heads and clothes that go together, instead of whatever the dice say.
//! Every outfit has one quiet color, one that speaks and at most one thing to smile about.

use super::Character;

/// Body, skin, hair and face.
const HEADS: [&str; 20] = [
    "body=regular; skin=plain:umber; hair=flat_top:ink; face=clean; shape=square; eyes=easy:dark",
    "body=tall; skin=freckles:peach; hair=waves:rust; shape=heart; eyes=lashes:green",
    "body=round; skin=plain:honey; hair=short:ink; face=beard:ink; shape=round; eyes=smiling:brown",
    "body=compact; skin=plain:chestnut; hair=afro:ink; shape=round; eyes=lashes:brown",
    "body=broad; skin=rosy:porcelain; hair=bald; face=handlebar:rust; shape=jaw; eyes=squint:blue",
    "body=regular; skin=plain:copper; hair=bun:brown; shape=long; eyes=awake:hazel",
    "body=tall; skin=plain:honey; hair=pompadour:ink; shape=long; eyes=sleepy:dark",
    "body=round; skin=rosy:porcelain; hair=side_part:silver; face=moustache:silver; shape=weathered; eyes=easy:gray",
    "body=regular; skin=plain:espresso; hair=braids:ink; shape=heart; eyes=lashes:dark",
    "body=compact; skin=freckles:porcelain; hair=shaggy:blond; shape=square; eyes=smiling:blue",
    "body=tall; skin=plain:chestnut; hair=short:ink; face=moustache:ink; shape=jaw; eyes=easy:brown",
    "body=regular; skin=plain:peach; hair=bob:ink; shape=round; eyes=awake:brown",
    "body=broad; skin=plain:umber; hair=bald; face=beard:ink; shape=square; eyes=sleepy:dark",
    "body=compact; skin=plain:copper; hair=curls:brown; shape=heart; eyes=smiling:hazel",
    "body=regular; skin=rosy:peach; hair=horseshoe:brown; face=moustache:brown; shape=weathered; eyes=squint:gray",
    "body=tall; skin=plain:espresso; hair=flat_top:ink; face=beard:ink; shape=long; eyes=awake:dark",
    "body=round; skin=freckles:honey; hair=ponytail:brown; shape=round; eyes=lashes:green",
    "body=broad; skin=plain:peach; hair=mullet:blond; face=handlebar:blond; shape=jaw; eyes=squint:blue",
    "body=compact; skin=plain:honey; hair=side_part:ink; shape=square; eyes=easy:dark",
    "body=regular; skin=plain:porcelain; hair=waves:silver; shape=weathered; eyes=smiling:blue",
];

/// What they have on.
const OUTFITS: [&str; 21] = [
    "top=tee:charcoal; bottoms=chinos:stone/brown; shoes=trainers:cream/teal",
    "hat=beanie:moss; top=tee:frost/navy/stripes; bottoms=turn_ups:drab; shoes=runners:frost/orange",
    "top=hawaiian:teal/cream; bottoms=shorts:tan/brown; shoes=sandals:brown/cream",
    "glasses=aviators:ink/amber; top=polo:navy/cream/chest_band; bottoms=chinos:tan/brown; shoes=trainers:navy/cream",
    "top=racer:navy/amber; bottoms=chinos:navy/ink; shoes=boots:black/ink; gloves=driving:brown",
    "hat=flat_cap:gray/ink; top=argyle:navy/sky; bottoms=chinos:gray/ink; shoes=golf:brown/cream",
    "top=tee:amber; bottoms=tracksuit:charcoal/amber; shoes=runners:charcoal/amber",
    "hat=bucket:cream/teal; top=polo:teal/cream; bottoms=shorts:cream/tan; shoes=trainers:teal/cream",
    "top=tee:cream/teal/zigzag; bottoms=chinos:navy/ink; shoes=trainers:cream/navy",
    "glasses=sunglasses:ink/teal; top=hawaiian:ink/lilac; bottoms=turn_ups:stone; shoes=trainers:lilac/cream",
    "top=polo:rust/cream; bottoms=chinos:charcoal/ink; shoes=boots:tan/ink",
    "hat=beanie:plum; glasses=clear:frost; top=tee:stone; bottoms=chinos:moss/brown; shoes=boots:brown/ink",
    "top=tee:sky/cream/chest_band; bottoms=tracksuit:navy/sky; shoes=runners:frost/sky",
    "hat=visor:amber/navy; top=polo:amber/navy/halves; bottoms=shorts:navy/cream; shoes=runners:navy/amber",
    "top=argyle:plum/cream/plain; bottoms=chinos:stone/brown; shoes=golf:plum/cream",
    "glasses=round:black; top=tee:pine; bottoms=turn_ups:tan; shoes=trainers:pine/cream",
    "top=racer:cream/orange/halves; bottoms=chinos:cream/orange; shoes=trainers:orange/cream",
    "top=tee:lilac; bottoms=chinos:charcoal/ink; shoes=trainers:cream/lilac",
    "hat=propeller:teal/amber; top=tee:frost; bottoms=shorts:teal/cream; shoes=trainers:amber/cream",
    "glasses=aviators:ink/amber; top=polo:mint/cream; bottoms=chinos:navy/ink; shoes=trainers:mint/navy",
    "top=hawaiian:navy/amber/sunset; bottoms=chinos:cream/tan; shoes=sandals:tan/navy",
];

/// The `i`th of them. Nobody comes twice before there are as many as heads times outfits.
pub fn folk(i: usize) -> Character {
    clad(i, &OUTFITS)
}

/// The same heads in the clothes of some other place.
pub fn clad(i: usize, outfits: &[&str]) -> Character {
    let head = HEADS[i % HEADS.len()];
    // The voice only says how they look at the world.
    let voice = super::cast::CAST[(i * 3 + 1) % super::cast::CAST.len()].key;
    let it = Character::from_text(&format!("voice={voice}; {head}; {}", outfits[i % outfits.len()]));
    if voice == "doug" { it.one_of_many() } else { it }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::people::Slot;

    /// A word that nobody knows would quietly become something else.
    #[test]
    fn everybody_has_on_what_is_written_there() {
        for piece in HEADS.iter().chain(&OUTFITS).chain(&crate::lot::STAFF).chain(&crate::lot::casino::people::STAFF).chain(&crate::lot::casino::people::EVENING).flat_map(|it| it.split(';')) {
            let (slot, value) = piece.trim().split_once('=').unwrap();
            let text = Character::from_text(piece).to_text();
            let there = text.split(';').map(str::trim).find_map(|p| p.strip_prefix(slot)?.strip_prefix('=')).unwrap_or_else(|| panic!("{slot}"));
            let same = value.split([':', '/']).zip(there.split([':', '/'])).all(|(a, b)| a == b) && value.split([':', '/']).count() <= there.split([':', '/']).count();
            assert!(same, "{piece} is {there}");
        }
        let all: std::collections::HashSet<_> = (0..HEADS.len() * OUTFITS.len()).map(|i| folk(i).picks).collect();
        assert_eq!(all.len(), HEADS.len() * OUTFITS.len());
        assert!((0..60).all(|i| folk(i).part(Slot::Gloves).key != "boxing"));
    }
}
