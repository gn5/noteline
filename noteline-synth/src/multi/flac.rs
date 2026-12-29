//! FLAC files, decoded whole (the community packs ship them): STREAMINFO, then frames of CONSTANT / VERBATIM / FIXED /
//! LPC subframes with Rice-coded residuals, wasted bits and the three stereo decorrelations. No crates; CRCs not checked
//! (a damaged frame ends the sound there).

use super::Audio;

struct Bits<'a> { b: &'a [u8], pos: usize }

impl Bits<'_> {
    fn bit(&mut self) -> Result<u32, String> {
        let byte = *self.b.get(self.pos >> 3).ok_or("FLAC: cut short")?;
        let v = (byte >> (7 - (self.pos & 7))) & 1;
        self.pos += 1;
        Ok(v as u32)
    }
    /// `n` bits (up to 32), most significant first.
    fn u(&mut self, n: u32) -> Result<u32, String> {
        let mut v: u64 = 0;
        let mut left = n;
        while left > 0 {
            if self.pos & 7 == 0 && left >= 8 {
                let byte = *self.b.get(self.pos >> 3).ok_or("FLAC: cut short")?;
                v = (v << 8) | byte as u64;
                self.pos += 8;
                left -= 8;
            } else {
                v = (v << 1) | self.bit()? as u64;
                left -= 1;
            }
        }
        Ok(v as u32)
    }
    fn s(&mut self, n: u32) -> Result<i32, String> {
        if n == 0 { return Ok(0); }
        if n > 32 { return Err("32-bit stereo FLAC with a side channel not read".into()); }
        let v = self.u(n)?;
        Ok(((v << (32 - n)) as i32) >> (32 - n))
    }
    fn unary(&mut self) -> Result<u32, String> {
        let mut n = 0;
        // whole zero bytes at once
        while self.pos & 7 == 0 && self.b.get(self.pos >> 3) == Some(&0) { n += 8; self.pos += 8; }
        while self.bit()? == 0 { n += 1; }
        Ok(n)
    }
    fn align(&mut self) { self.pos = (self.pos + 7) & !7; }
    /// The frame header's UTF-8-like coded number (skipped: frames are read in order).
    fn utf8(&mut self) -> Result<(), String> {
        let first = self.u(8)?;
        let extra = (first as u8).leading_ones().saturating_sub(1);
        for _ in 0..extra { self.u(8)?; }
        Ok(())
    }
}

/// The sound in a FLAC file's bytes, or why not.
pub fn read(b: &[u8]) -> Result<Audio, String> {
    if b.len() < 8 || &b[0..4] != b"fLaC" { return Err("not a FLAC file".into()); }
    let mut i = 4;
    let (mut rate, mut chans, mut bps, mut total) = (0u32, 0usize, 0u32, 0u64);
    loop {
        if i + 4 > b.len() { return Err("FLAC: no frames".into()); }
        let (last, kind, len) = (b[i] & 0x80 != 0, b[i] & 0x7F, u32::from_be_bytes([0, b[i + 1], b[i + 2], b[i + 3]]) as usize);
        if kind == 0 && i + 4 + 18 <= b.len() {
            let s = &b[i + 4..];
            rate = (s[10] as u32) << 12 | (s[11] as u32) << 4 | (s[12] as u32) >> 4;
            chans = (((s[12] >> 1) & 7) + 1) as usize;
            bps = ((((s[12] & 1) << 4) | (s[13] >> 4)) + 1) as u32;
            total = ((s[13] & 15) as u64) << 32 | u32::from_be_bytes([s[14], s[15], s[16], s[17]]) as u64;
        }
        i += 4 + len;
        if last { break; }
    }
    if rate == 0 || chans == 0 { return Err("FLAC: no STREAMINFO".into()); }
    let scale = 1.0 / (1u64 << (bps - 1)) as f32;
    let mut out: Vec<f32> = Vec::with_capacity(total as usize * chans);
    let mut r = Bits { b, pos: i * 8 };
    let mut chan_buf: Vec<Vec<i32>> = vec![Vec::new(); chans];
    while (r.pos >> 3) + 2 < b.len() {
        // a frame starts with the sync code 0xFFF8 / 0xFFF9
        r.align();
        let at = r.pos >> 3;
        if b[at] != 0xFF || b[at + 1] & 0xFC != 0xF8 { break; }
        match frame(&mut r, rate, chans, bps, &mut chan_buf) {
            Ok(n) => for k in 0..n { for c in chan_buf.iter() { out.push(c[k] as f32 * scale); } },
            Err(_) => break,
        }
    }
    if out.is_empty() { return Err("FLAC: no sound".into()); }
    Ok(Audio::new(out, chans, rate))
}

/// One frame into `bufs` (a channel each); its block size.
fn frame(r: &mut Bits, rate: u32, chans: usize, bps: u32, bufs: &mut [Vec<i32>]) -> Result<usize, String> {
    r.u(16)?;
    let (bs_code, rate_code) = (r.u(4)?, r.u(4)?);
    let (assign, size_code) = (r.u(4)?, r.u(3)?);
    r.u(1)?;
    r.utf8()?;
    let block = match bs_code {
        1 => 192,
        2..=5 => 576 << (bs_code - 2),
        6 => r.u(8)? as usize + 1,
        7 => r.u(16)? as usize + 1,
        8..=15 => 256 << (bs_code - 8),
        _ => return Err("FLAC: reserved block size".into()),
    };
    match rate_code { 12 => { r.u(8)?; } 13 | 14 => { r.u(16)?; } _ => {} }
    let _ = rate;
    r.u(8)?;   // CRC-8
    let bits = match size_code { 1 => 8, 2 => 12, 4 => 16, 5 => 20, 6 => 24, 7 => 32, _ => bps };
    let n_ch = if assign < 8 { assign as usize + 1 } else { 2 };
    if n_ch != chans { return Err("FLAC: channel count changed".into()); }
    for (c, buf) in bufs.iter_mut().enumerate() {
        // the side channel carries one more bit
        let side = matches!((assign, c), (8, 1) | (9, 0) | (10, 1));
        buf.clear();
        buf.resize(block, 0);
        subframe(r, bits + side as u32, buf)?;
    }
    if chans == 2 {
        let (a, rest) = bufs.split_at_mut(1);
        let (l, s) = (&mut a[0], &mut rest[0]);
        for k in 0..block {
            let (x, y) = (l[k], s[k]);
            match assign {
                8 => s[k] = x - y,                                   // left / side
                9 => l[k] = x + y,                                   // side / right
                10 => { let m = (x << 1) | (y & 1); l[k] = (m + y) >> 1; s[k] = (m - y) >> 1; }   // mid / side
                _ => {}
            }
        }
    }
    r.align();
    r.u(16)?;  // CRC-16
    Ok(block)
}

fn subframe(r: &mut Bits, bits: u32, out: &mut [i32]) -> Result<(), String> {
    r.u(1)?;
    let kind = r.u(6)?;
    let wasted = if r.bit()? == 1 { r.unary()? + 1 } else { 0 };
    let bits = bits - wasted;
    let n = out.len();
    match kind {
        0 => { let v = r.s(bits)?; out.fill(v); }
        1 => for o in out.iter_mut() { *o = r.s(bits)?; },
        8..=12 => {
            let order = (kind - 8) as usize;
            if order > n { return Err("FLAC: order past the block".into()); }
            for o in out.iter_mut().take(order) { *o = r.s(bits)?; }
            residual(r, order, out)?;
            for k in order..n {
                let p: i64 = match order {
                    0 => 0,
                    1 => out[k - 1] as i64,
                    2 => 2 * out[k - 1] as i64 - out[k - 2] as i64,
                    3 => 3 * out[k - 1] as i64 - 3 * out[k - 2] as i64 + out[k - 3] as i64,
                    _ => 4 * out[k - 1] as i64 - 6 * out[k - 2] as i64 + 4 * out[k - 3] as i64 - out[k - 4] as i64,
                };
                out[k] = (out[k] as i64 + p) as i32;
            }
        }
        32..=63 => {
            let order = (kind - 31) as usize;
            if order > n { return Err("FLAC: order past the block".into()); }
            for o in out.iter_mut().take(order) { *o = r.s(bits)?; }
            let prec = r.u(4)? + 1;
            if prec == 16 { return Err("FLAC: bad precision".into()); }
            let shift = r.s(5)?.max(0);
            let mut coef = [0i64; 32];
            for c in coef.iter_mut().take(order) { *c = r.s(prec)? as i64; }
            residual(r, order, out)?;
            for k in order..n {
                let mut sum: i64 = 0;
                for (j, c) in coef.iter().enumerate().take(order) { sum += c * out[k - 1 - j] as i64; }
                out[k] = (out[k] as i64 + (sum >> shift)) as i32;
            }
        }
        _ => return Err("FLAC: reserved subframe".into()),
    }
    if wasted > 0 { for o in out.iter_mut() { *o <<= wasted; } }
    Ok(())
}

/// The residual after the warm-up samples, into `out[order..]`.
fn residual(r: &mut Bits, order: usize, out: &mut [i32]) -> Result<(), String> {
    let method = r.u(2)?;
    let pbits = if method == 1 { 5 } else if method == 0 { 4 } else { return Err("FLAC: reserved residual".into()) };
    let parts = 1usize << r.u(4)?;
    let n = out.len();
    let per = n / parts;
    let mut k = order;
    for p in 0..parts {
        let count = if p == 0 { per.checked_sub(order).ok_or("FLAC: bad partition")? } else { per };
        let param = r.u(pbits)?;
        if param == (1 << pbits) - 1 {
            let raw = r.u(5)?;
            for _ in 0..count { out[k] = r.s(raw)?; k += 1; }
        } else {
            for _ in 0..count {
                let q = r.unary()?;
                let v = ((q as u64) << param) | r.u(param)? as u64;
                out[k] = ((v >> 1) as i64 ^ -((v & 1) as i64)) as i32;
                k += 1;
            }
        }
    }
    Ok(())
}
