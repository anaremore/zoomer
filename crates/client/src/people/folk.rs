//! People who come to a meet to be seen there, or to a road to watch: heads and clothes that go together, instead of whatever the dice say.
//! Every outfit has one quiet color, one that speaks and at most one thing to smile about.

use sim::Kind;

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

/// Those who come to watch: what one puts on at the sea. Loud shirts live here.
pub const SEASIDE: [&str; 13] = [
    "top=hawaiian:teal/cream; bottoms=shorts:cream/tan; shoes=sandals:brown/cream",
    "hat=bucket:cream/teal; top=tee:frost/navy/stripes; bottoms=shorts:navy/cream; shoes=trainers:cream/navy",
    "glasses=sunglasses:ink/teal; top=tee:lilac; bottoms=turn_ups:stone; shoes=sandals:tan/cream",
    "top=hawaiian:orange/cream/sunset; bottoms=shorts:stone/brown; shoes=trainers:cream/orange",
    "hat=visor:cream/teal; top=polo:mint/cream; bottoms=shorts:cream/tan; shoes=trainers:mint/cream",
    "top=tee:amber; bottoms=shorts:teal/cream/stripes; shoes=sandals:brown/cream",
    "glasses=aviators:ink/amber; top=hawaiian:navy/sky/waves; bottoms=shorts:tan/brown; shoes=sandals:brown/navy",
    "top=tee:cream/teal/chest_band; bottoms=turn_ups:drab; shoes=runners:frost/teal",
    "hat=flat_cap:stone/tan; top=polo:sky/cream; bottoms=chinos:cream/tan; shoes=trainers:cream/sky",
    "top=robe:cream/teal/stripes; bottoms=shorts:teal/cream; shoes=sandals:tan/cream",
    "glasses=huge:amber/teal; top=tee:charcoal; bottoms=shorts:cream/tan; shoes=trainers:charcoal/cream",
    "hat=bucket:amber/cream; top=hawaiian:mint/orange; bottoms=shorts:cream/tan; shoes=sandals:brown/cream",
    "top=polo:navy/cream/stripes; bottoms=turn_ups:stone; shoes=trainers:navy/cream",
];

/// The same out in the country, where it blows and the grass is wet.
pub const COUNTRY: [&str; 13] = [
    "hat=flat_cap:olive/brown; top=argyle:pine/cream; bottoms=chinos:tan/brown; shoes=boots:brown/ink",
    "top=tee:stone; bottoms=turn_ups:drab; shoes=boots:tan/ink",
    "hat=beanie:rust; top=tee:navy/cream/chest_band; bottoms=chinos:stone/brown; shoes=trainers:cream/navy",
    "top=polo:teal/cream; bottoms=chinos:tan/brown; shoes=trainers:teal/cream",
    "glasses=round:black; top=argyle:rust/cream/plain; bottoms=chinos:charcoal/ink; shoes=boots:brown/ink",
    "hat=bucket:moss/tan; top=polo:cream/moss; bottoms=shorts:tan/brown; shoes=boots:tan/ink",
    "top=leather:brown/cream; bottoms=torn:sky/amber; shoes=boots:brown/ink",
    "hat=visor:cream/rust; top=polo:rust/cream/chest_band; bottoms=chinos:cream/tan; shoes=golf:cream/brown",
    "top=tee:amber/cream/stripes; bottoms=turn_ups:moss; shoes=runners:frost/orange",
    "glasses=aviators:ink/amber; top=tee:pine; bottoms=chinos:stone/brown; shoes=trainers:pine/cream",
    "hat=beanie:moss; glasses=clear:frost; top=argyle:navy/sky; bottoms=chinos:navy/ink; shoes=boots:tan/ink",
    "top=polo:plum/cream; bottoms=chinos:stone/brown; shoes=trainers:cream/plum",
    "hat=flat_cap:gray/ink; top=tee:sky; bottoms=chinos:charcoal/ink; shoes=boots:black/ink",
];

/// The same in the city at night. Two of them have dressed for a concert.
pub const CITY: [&str; 13] = [
    "hat=beanie:charcoal; top=leather:ink/cream; bottoms=chinos:charcoal/ink; shoes=boots:black/ink",
    "top=tee:lilac; bottoms=tracksuit:charcoal/lilac; shoes=runners:charcoal/lilac",
    "glasses=clear:frost; top=argyle:plum/cream/plain; bottoms=chinos:ink/ink; shoes=trainers:cream/plum",
    "hair=mohawk:lime; top=leather:ink/cream; bottoms=torn:sky/cherry; shoes=tall:cherry/amber",
    "hat=bucket:ink/amber; top=tee:amber; bottoms=chinos:navy/ink; shoes=trainers:amber/cream",
    "top=racer:navy/teal; bottoms=tracksuit:navy/teal; shoes=runners:frost/teal",
    "hat=flat_cap:charcoal/ink; top=polo:mint/cream; bottoms=chinos:charcoal/ink; shoes=trainers:mint/cream",
    "top=tee:cream/ink/stripes; bottoms=torn:charcoal/amber; shoes=boots:black/ink",
    "glasses=shield:ink/teal; top=racer:cream/teal; bottoms=tracksuit:teal/cream; shoes=runners:frost/teal",
    "hat=beanie:orange; top=tee:charcoal; bottoms=turn_ups:drab; shoes=trainers:orange/cream",
    "top=leather:cherry/cream; bottoms=torn:ink/teal; shoes=boots:black/ink",
    "glasses=round:black; top=polo:sky/cream/chest_band; bottoms=chinos:navy/ink; shoes=trainers:cream/sky",
    "top=hawaiian:ink/lilac; bottoms=chinos:charcoal/ink; shoes=trainers:lilac/cream",
];

/// The same with a flight to catch, or on a tour: something comfortable, and something for wherever they are going.
pub const TRAVEL: [&str; 13] = [
    "top=tee:stone; bottoms=tracksuit:charcoal/cream; shoes=runners:frost/orange",
    "hat=bucket:cream/teal; top=hawaiian:teal/amber; bottoms=shorts:cream/tan; shoes=sandals:brown/cream",
    "glasses=round:black; top=tuxedo:charcoal/cream; bottoms=chinos:charcoal/ink; shoes=golf:black/cream",
    "top=polo:navy/cream; bottoms=chinos:tan/brown; shoes=trainers:navy/cream",
    "hat=beanie:teal; top=argyle:cream/teal/plain; bottoms=chinos:navy/ink; shoes=trainers:cream/teal",
    "top=tee:sky/cream/chest_band; bottoms=turn_ups:stone; shoes=trainers:sky/cream",
    "glasses=sunglasses:ink/amber; top=leather:brown/cream; bottoms=chinos:navy/ink; shoes=boots:tan/ink",
    "hat=visor:amber/navy; top=polo:amber/navy; bottoms=shorts:navy/cream; shoes=trainers:cream/navy",
    "top=argyle:plum/cream; bottoms=chinos:charcoal/ink; shoes=golf:plum/cream",
    "top=tee:moss; bottoms=turn_ups:tan; shoes=boots:brown/ink",
    "hat=flat_cap:navy/ink; glasses=clear:frost; top=polo:cream/navy/stripes; bottoms=chinos:stone/brown; shoes=trainers:navy/cream",
    "top=hawaiian:navy/amber/sunset; bottoms=chinos:cream/tan; shoes=sandals:tan/navy",
    "top=racer:cream/teal; bottoms=tracksuit:teal/cream; shoes=runners:frost/teal",
];

/// The same where golf is played. Here everybody knows what one wears, and a few have overdone it.
pub const GALLERY: [&str; 13] = [
    "hat=visor:cream/teal; top=polo:teal/cream; bottoms=chinos:cream/tan; shoes=golf:cream/brown",
    "hat=flat_cap:gray/ink; top=argyle:navy/sky; bottoms=plus_fours:gray/cream; shoes=golf:brown/cream",
    "top=polo:rust/cream/chest_band; bottoms=chinos:stone/brown; shoes=trainers:rust/cream",
    "glasses=sunglasses:ink/amber; top=polo:mint/cream; bottoms=shorts:navy/cream; shoes=golf:navy/cream",
    "hat=bucket:cream/navy; top=tee:frost/navy/stripes; bottoms=chinos:navy/ink; shoes=trainers:cream/navy",
    "top=argyle:pine/amber; bottoms=chinos:tan/brown; shoes=golf:brown/cream",
    "hat=visor:navy/amber; top=polo:amber/navy/halves; bottoms=shorts:cream/tan; shoes=trainers:navy/cream",
    "glasses=round:black; top=argyle:cream/plum; bottoms=chinos:charcoal/ink; shoes=golf:plum/cream",
    "top=polo:lilac/cream; bottoms=checks:cream/lilac; shoes=golf:cream/plum",
    "hat=flat_cap:tan/brown; top=polo:cream/tan; bottoms=chinos:brown/ink; shoes=golf:brown/cream",
    "top=tee:pine; bottoms=turn_ups:stone; shoes=trainers:pine/cream",
    "hat=bucket:amber/teal; glasses=aviators:ink/amber; top=hawaiian:teal/cream; bottoms=shorts:tan/brown; shoes=sandals:brown/cream",
    "top=polo:sky/cream/stripes; bottoms=chinos:cream/tan; shoes=golf:cream/navy",
];

/// Who gets thrown out of a van, a truck or a taxi: what one puts on for a day at the wheel.
const VAN: [&str; 7] = [
    "top=uniform:tan/brown; bottoms=uniform:brown/tan; shoes=boots:brown/ink",
    "hat=visor:teal/cream; top=polo:teal/cream; bottoms=shorts:navy/cream; shoes=trainers:cream/teal",
    "top=hi_vis:orange/navy; bottoms=chinos:navy/ink; shoes=boots:tan/ink",
    "hat=beanie:charcoal; top=tee:stone; bottoms=turn_ups:drab; shoes=boots:brown/ink",
    "top=polo:plum/cream; bottoms=chinos:charcoal/ink; shoes=trainers:plum/cream",
    "hat=flat_cap:olive/brown; top=tee:cream/moss/stripes; bottoms=chinos:tan/brown; shoes=boots:tan/ink",
    "glasses=clear:frost; top=tee:orange; bottoms=chinos:navy/ink; shoes=trainers:cream/orange",
];
const TRUCK: [&str; 7] = [
    "hat=visor:rust/cream; top=leather:brown/cream; bottoms=torn:sky/amber; shoes=boots:brown/ink",
    "hat=beanie:moss; top=tee:stone; bottoms=chinos:navy/ink; shoes=boots:tan/ink",
    "top=tee:navy/cream/stripes; bottoms=chinos:stone/brown; shoes=boots:brown/ink",
    "glasses=aviators:ink/amber; top=hi_vis:amber/navy; bottoms=chinos:navy/ink; shoes=boots:tan/ink",
    "hat=flat_cap:brown/tan; top=polo:rust/cream; bottoms=torn:sky/cream; shoes=boots:brown/ink",
    "top=leather:navy/cream; bottoms=chinos:charcoal/ink; shoes=boots:black/ink",
    "hat=bucket:olive/tan; top=hawaiian:pine/cream; bottoms=turn_ups:drab; shoes=sandals:brown/cream",
];
const TAXI: [&str; 7] = [
    "hat=flat_cap:gray/ink; top=argyle:amber/ink; bottoms=chinos:charcoal/ink; shoes=golf:brown/cream",
    "top=hawaiian:amber/cream; bottoms=chinos:stone/brown; shoes=sandals:brown/cream",
    "glasses=aviators:ink/amber; top=polo:amber/ink; bottoms=chinos:ink/ink; shoes=trainers:cream/ink",
    "hat=flat_cap:ink/amber; top=leather:brown/cream; bottoms=chinos:tan/brown; shoes=boots:brown/ink",
    "top=argyle:charcoal/amber/plain; bottoms=chinos:stone/brown; shoes=golf:black/cream",
    "glasses=round:black; top=polo:cream/amber/chest_band; bottoms=chinos:charcoal/ink; shoes=trainers:amber/cream",
    "hat=beanie:amber; top=tee:charcoal; bottoms=tracksuit:charcoal/amber; shoes=runners:charcoal/amber",
];

/// Whoever sits in something from the road.
pub fn driver(kind: Kind, i: usize) -> Character {
    match kind {
        Kind::Van => clad(i, &VAN),
        Kind::Truck | Kind::Dumper => clad(i, &TRUCK),
        Kind::Taxi => clad(i, &TAXI),
        _ => folk(i),
    }
}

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
        for piece in HEADS.iter().chain(&OUTFITS).chain(&crate::lot::STAFF).chain(&crate::lot::casino::people::STAFF).chain(&crate::lot::casino::people::EVENING).chain([SEASIDE, COUNTRY, CITY, TRAVEL, GALLERY].iter().flatten()).chain([VAN, TRUCK, TAXI].iter().flatten()).flat_map(|it| it.split(';')) {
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
