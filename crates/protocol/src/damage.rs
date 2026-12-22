//! What is broken on a car, as sent many times per second. See `sim::Damage`.
//!
//! Nearly every car is whole, and then this is a single byte. Otherwise it says which
//! parts have something, and how bad each of those is.

use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{Error, SeqAccess, Visitor},
    ser::SerializeTuple,
};
use sim::{PARTS, Part, WORST};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Damage(pub sim::Damage);

/// Bent steering pulls to the left. The bits below it are the parts.
const BENT_LEFT: u16 = 1 << PARTS;

impl Serialize for Damage {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let hurt = Part::ALL.into_iter().filter(|p| self.0.level(*p) > 0);
        let which = hurt.clone().fold(if self.0.bent_left { BENT_LEFT } else { 0 }, |bits, p| bits | 1 << p as u16);
        let mut all = to.serialize_tuple(1 + hurt.clone().count())?;
        all.serialize_element(&which)?;
        for part in hurt {
            all.serialize_element(&self.0.level(part))?;
        }
        all.end()
    }
}

impl<'de> Deserialize<'de> for Damage {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct Levels;
        impl<'de> Visitor<'de> for Levels {
            type Value = Damage;

            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("the parts that are broken and how badly")
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut all: A) -> Result<Damage, A::Error> {
                let short = || A::Error::custom("too short");
                let which: u16 = all.next_element()?.ok_or_else(short)?;
                let mut levels = [0; PARTS];
                for (i, level) in levels.iter_mut().enumerate().filter(|(i, _)| which & 1 << i != 0) {
                    *level = all.next_element()?.ok_or_else(short)?;
                    if !(1..=WORST).contains(level) {
                        return Err(A::Error::custom(format!("part {i} can't be at {level}")));
                    }
                }
                let damage = sim::Damage::from_levels(levels, which & BENT_LEFT != 0);
                if which >= BENT_LEFT << 1 || damage.bent_left != (which & BENT_LEFT != 0) {
                    return Err(A::Error::custom("there is no such part"));
                }
                Ok(Damage(damage))
            }
        }
        from.deserialize_tuple(1 + PARTS, Levels)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::encode;

    fn back(bytes: &[u8]) -> Option<Damage> {
        match postcard::take_from_bytes(bytes) {
            Ok((damage, [])) => Some(damage),
            _ => None,
        }
    }

    #[test]
    fn a_whole_car_costs_one_byte_and_a_wreck_thirteen() {
        assert_eq!(encode(&Damage::default()), [0]);
        assert_eq!(back(&[0]), Some(Damage::default()));
        let worst = Damage(sim::Damage::from_levels([WORST; PARTS], true));
        assert_eq!(encode(&worst).len(), 2 + PARTS);
        assert_eq!(back(&encode(&worst)), Some(worst));
        for part in Part::ALL {
            for level in 1..=WORST {
                let mut one = sim::Damage::default();
                one.set(part, level);
                one.bent_left = part == Part::Steering && level % 2 == 0;
                let bytes = encode(&Damage(one));
                assert!(bytes.len() <= 3);
                assert_eq!(back(&bytes), Some(Damage(one)));
            }
        }
    }

    #[test]
    fn nonsense_is_refused() {
        for bytes in [
            &[][..],
            // A part with nothing wrong, one worse than possible, and one that is missing.
            &[1, 0],
            &[1, 101],
            &[1],
            // Steering that is bent and whole at once, and a part nobody has heard of.
            &encode(&BENT_LEFT),
            &encode(&(BENT_LEFT << 1)),
            &[0, 0],
        ] {
            assert_eq!(back(bytes), None, "{bytes:?}");
        }
    }
}
