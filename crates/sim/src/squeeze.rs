//! Packs numbers tightly: each yes or no costs less the better it could be guessed
//! from the ones before. This is the range coder of LZMA, in whole numbers only.
//!
//! Reading never fails half way and never goes past the end of the data: whoever reads
//! asks `Reader::is_sound` whether what came out can be believed.

const TOP: u32 = 1 << 24;
/// Guesses are out of 2048, and move by 1/16 of the way each time.
const FULL: u32 = 2048;
const PACE: u32 = 4;

/// How likely a "no" is.
#[derive(Clone, Copy)]
pub(crate) struct Guess(u16);

impl Guess {
    pub const EVEN: Guess = Guess(FULL as u16 / 2);

    fn learn(&mut self, bit: bool) {
        if bit {
            self.0 -= self.0 >> PACE;
        } else {
            self.0 += (FULL as u16 - self.0) >> PACE;
        }
    }
}

/// Writes or reads: either way the same steps happen in the same order, so one piece
/// of code describes the format for both.
pub(crate) trait Coder {
    /// Writes the bit given, or ignores it and returns the one read.
    fn bit(&mut self, guess: &mut Guess, bit: bool) -> bool;
    /// The same for `count` bits that nobody could guess.
    fn plain(&mut self, count: u32, bits: u32) -> u32;
}

pub(crate) struct Writer {
    low: u64,
    range: u32,
    cache: u8,
    waiting: usize,
    out: Vec<u8>,
}

impl Writer {
    pub fn new() -> Self {
        Self { low: 0, range: u32::MAX, cache: 0, waiting: 1, out: Vec::new() }
    }

    fn shift(&mut self) {
        if self.low < 0xff00_0000 || self.low > u64::from(u32::MAX) {
            let carry = (self.low >> 32) as u8;
            self.out.push(self.cache.wrapping_add(carry));
            for _ in 1..self.waiting {
                self.out.push(0xff_u8.wrapping_add(carry));
            }
            self.waiting = 0;
            self.cache = (self.low >> 24) as u8;
        }
        self.waiting += 1;
        self.low = (self.low & 0x00ff_ffff) << 8;
    }

    fn settle(&mut self) {
        while self.range < TOP {
            self.range <<= 8;
            self.shift();
        }
    }

    pub fn finish(mut self) -> Vec<u8> {
        for _ in 0..5 {
            self.shift();
        }
        // The first byte is always zero.
        self.out.remove(0);
        self.out
    }
}

impl Coder for Writer {
    fn bit(&mut self, guess: &mut Guess, bit: bool) -> bool {
        let bound = (self.range / FULL) * u32::from(guess.0);
        if bit {
            self.low += u64::from(bound);
            self.range -= bound;
        } else {
            self.range = bound;
        }
        guess.learn(bit);
        self.settle();
        bit
    }

    fn plain(&mut self, count: u32, bits: u32) -> u32 {
        for i in (0..count).rev() {
            self.range >>= 1;
            if bits >> i & 1 == 1 {
                self.low += u64::from(self.range);
            }
            self.settle();
        }
        bits
    }
}

pub(crate) struct Reader<'a> {
    data: &'a [u8],
    at: usize,
    range: u32,
    code: u32,
}

impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        let mut reader = Self { data, at: 0, range: u32::MAX, code: 0 };
        for _ in 0..4 {
            reader.next();
        }
        reader
    }

    fn next(&mut self) {
        let byte = self.data.get(self.at).copied().unwrap_or(0);
        self.at += 1;
        self.code = self.code << 8 | u32::from(byte);
    }

    /// False once it had to make up data that isn't there.
    pub fn is_sound(&self) -> bool {
        self.at <= self.data.len()
    }

    fn settle(&mut self) {
        while self.range < TOP {
            self.range <<= 8;
            self.next();
        }
    }
}

impl Coder for Reader<'_> {
    fn bit(&mut self, guess: &mut Guess, _: bool) -> bool {
        let bound = (self.range / FULL) * u32::from(guess.0);
        let bit = self.code >= bound;
        if bit {
            self.code -= bound;
            self.range -= bound;
        } else {
            self.range = bound;
        }
        guess.learn(bit);
        self.settle();
        bit
    }

    fn plain(&mut self, count: u32, _: u32) -> u32 {
        let mut bits = 0;
        for _ in 0..count {
            self.range >>= 1;
            let bit = self.code >= self.range;
            if bit {
                self.code -= self.range;
            }
            bits = bits << 1 | u32::from(bit);
            self.settle();
        }
        bits
    }
}

/// Guesses for whole numbers below 65536, small ones being cheapest: first how many
/// bits it has, then the bits.
#[derive(Clone)]
pub(crate) struct Number {
    length: [Guess; 32],
    /// The bits after the first, for each length. Only the top two are worth guessing.
    high: [[Guess; 4]; 17],
}

impl Number {
    pub const NEW: Self = Self { length: [Guess::EVEN; 32], high: [[Guess::EVEN; 4]; 17] };

    pub fn code(&mut self, c: &mut impl Coder, value: u16) -> u16 {
        let mut length = u16::BITS - value.leading_zeros();
        let mut node = 1;
        for i in (0..5).rev() {
            node = node * 2 + usize::from(c.bit(&mut self.length[node], length >> i & 1 == 1));
        }
        // Damaged data can claim more bits than there are.
        length = (node as u32 - 32).min(u16::BITS);
        if length < 2 {
            return length as u16;
        }
        let (rest, mut left) = (u32::from(value), length - 1);
        let (mut read, mut node) = (1_u32, 1);
        for _ in 0..left.min(2) {
            left -= 1;
            let bit = c.bit(&mut self.high[length as usize][node], rest >> left & 1 == 1);
            node = node * 2 + usize::from(bit);
            read = read << 1 | u32::from(bit);
        }
        (read << left | c.plain(left, rest & ((1 << left) - 1))) as u16
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_goes_in_comes_out() {
        let values: Vec<u16> = (0..60_000_u32).map(|i| (i.wrapping_mul(2_654_435_761) >> (16 + i % 16)) as u16).collect();
        let mut writer = Writer::new();
        let (mut number, mut guess) = (Number::NEW, Guess::EVEN);
        for &v in &values {
            number.code(&mut writer, v);
            writer.bit(&mut guess, v % 7 == 0);
        }
        let data = writer.finish();
        let mut reader = Reader::new(&data);
        let (mut number, mut guess) = (Number::NEW, Guess::EVEN);
        for &v in &values {
            assert_eq!(number.code(&mut reader, 0), v);
            assert_eq!(reader.bit(&mut guess, false), v % 7 == 0);
        }
        assert!(reader.is_sound());
        // Nothing left over, and it is noticed when the end is missing.
        assert!(data.len() - reader.at <= 1);
        let mut short = Reader::new(&data[..data.len() / 2]);
        let mut number = Number::NEW;
        for _ in 0..values.len() {
            number.code(&mut short, 0);
        }
        assert!(!short.is_sound());
    }

    #[test]
    fn repetition_costs_next_to_nothing() {
        let mut writer = Writer::new();
        let mut number = Number::NEW;
        for _ in 0..10_000 {
            number.code(&mut writer, 4);
        }
        let size = writer.finish().len();
        assert!(size < 1000, "{size}");
    }
}
