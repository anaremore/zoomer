//! Just enough WAV writing to check the sound without speakers.

/// Header for 16-bit stereo.
pub fn header(rate: u32, frames: u32) -> [u8; 44] {
    let bytes = frames * 4;
    let mut h = [0; 44];
    h[0..4].copy_from_slice(b"RIFF");
    h[4..8].copy_from_slice(&(36 + bytes).to_le_bytes());
    h[8..16].copy_from_slice(b"WAVEfmt ");
    h[16..20].copy_from_slice(&16u32.to_le_bytes());
    h[20..22].copy_from_slice(&1u16.to_le_bytes());
    h[22..24].copy_from_slice(&2u16.to_le_bytes());
    h[24..28].copy_from_slice(&rate.to_le_bytes());
    h[28..32].copy_from_slice(&(rate * 4).to_le_bytes());
    h[32..34].copy_from_slice(&4u16.to_le_bytes());
    h[34..36].copy_from_slice(&16u16.to_le_bytes());
    h[36..40].copy_from_slice(b"data");
    h[40..44].copy_from_slice(&bytes.to_le_bytes());
    h
}

pub fn frame(sides: [f32; 2]) -> [u8; 4] {
    let [l, r] = sides.map(|x| ((x.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    [l[0], l[1], r[0], r[1]]
}
