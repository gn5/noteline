//! WAV files (RIFF, PCM 8 / 16 / 24 / 32-bit integer or 32 / 64-bit float, WAVE_FORMAT_EXTENSIBLE too): what the
//! Tonverk packs ship. Read whole into `Audio` (f32, interleaved). No crates.

use super::Audio;

fn u16le(b: &[u8], i: usize) -> u16 { u16::from_le_bytes([b[i], b[i + 1]]) }
fn u32le(b: &[u8], i: usize) -> u32 { u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) }

/// The sound in a WAV file's bytes, or why not.
pub fn read(b: &[u8]) -> Result<Audio, String> {
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" { return Err("not a WAV file".into()); }
    let mut fmt: Option<(u16, u16, u32, u16)> = None;
    let mut data: Option<&[u8]> = None;
    let mut i = 12;
    while i + 8 <= b.len() {
        let (id, len) = (&b[i..i + 4], u32le(b, i + 4) as usize);
        let body = &b[i + 8..(i + 8 + len).min(b.len())];
        match id {
            b"fmt " if body.len() >= 16 => {
                let mut tag = u16le(body, 0);
                if tag == 0xFFFE && body.len() >= 26 { tag = u16le(body, 24); }   // extensible: the sub-format's first two bytes
                fmt = Some((tag, u16le(body, 2), u32le(body, 4), u16le(body, 14)));
            }
            b"data" => data = Some(body),
            _ => {}
        }
        i += 8 + len + (len & 1);
    }
    let (tag, chans, rate, bits) = fmt.ok_or("no fmt chunk")?;
    let data = data.ok_or("no data chunk")?;
    if chans == 0 || rate == 0 { return Err("no channels".into()); }
    let bytes = (bits as usize).div_ceil(8);
    let n = data.len() / bytes.max(1);
    let mut out = Vec::with_capacity(n);
    match (tag, bits) {
        (1, 8) => out.extend(data.iter().map(|&x| (x as f32 - 128.0) / 128.0)),
        (1, 16) => out.extend(data.as_chunks::<2>().0.iter().map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0)),
        (1, 24) => out.extend(data.as_chunks::<3>().0.iter().map(|c| (i32::from_le_bytes([0, c[0], c[1], c[2]]) >> 8) as f32 / 8_388_608.0)),
        (1, 32) => out.extend(data.as_chunks::<4>().0.iter().map(|c| i32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f32 / 2_147_483_648.0)),
        (3, 32) => out.extend(data.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))),
        (3, 64) => out.extend(data.as_chunks::<8>().0.iter().map(|c| f64::from_le_bytes(*c) as f32)),
        _ => return Err(format!("WAV format {tag} at {bits} bits not read")),
    }
    let chans = chans as usize;
    out.truncate(out.len() / chans * chans);
    Ok(Audio::new(out, chans, rate))
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_what_the_synth_writes() {
        let l: Vec<f32> = (0..100).map(|i| (i as f32 / 10.0).sin() * 0.5).collect();
        let r: Vec<f32> = l.iter().map(|x| -x).collect();
        let a = super::read(&crate::wav(&l, &r, 48000)).unwrap();
        assert_eq!((a.chans, a.rate, a.frames()), (2, 48000, 100));
        for i in 0..100 { assert!((a.data[2 * i] - l[i]).abs() < 1e-4 && (a.data[2 * i + 1] - r[i]).abs() < 1e-4); }
    }
}
