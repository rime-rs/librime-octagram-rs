use super::MAX_UNICODE;

#[derive(Clone)]
pub(super) struct Encoded {
    bytes: [u8; MAX_UNICODE * 4],
    pub(super) starts: [u8; MAX_UNICODE],
    pub(super) len: usize,
    pub(super) count: usize,
}
impl Encoded {
    fn empty() -> Self {
        Self {
            bytes: [0; MAX_UNICODE * 4],
            starts: [0; MAX_UNICODE],
            len: 0,
            count: 0,
        }
    }
    fn put(&mut self, b: u8) {
        self.bytes[self.len] = b;
        self.len += 1;
    }
    fn push(&mut self, mut u: u32) {
        self.starts[self.count] = self.len as u8;
        if u < 0x80 {
            self.put(if u == 0 { 0xe0 } else { u as u8 });
        } else if (0x4000..0xa000).contains(&u) {
            if u & 0xff == 0 {
                self.put(0xe1);
                self.put(((u >> 8) + 0x40) as u8);
            } else {
                self.put(((u >> 8) + 0x40) as u8);
                self.put(u as u8);
            }
        } else {
            let mut bits: i32 = 32;
            while bits > 0 && u & 0xfe00_0000 == 0 {
                bits -= 7;
                u <<= 7;
            }
            let mut n = (bits + 6) / 7;
            self.put(0xe0 | n as u8);
            while n > 0 {
                self.put((((u >> 25) & 0x7f) | 0x80) as u8);
                u <<= 7;
                n -= 1;
            }
        }
        self.count += 1;
    }
    pub(super) fn bytes(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
    #[cfg(any(test, feature = "official", feature = "evo"))]
    #[inline]
    pub(super) fn min_prefix_bytes(&self, chars: i32) -> usize {
        if chars <= 0 {
            0
        } else if chars as usize > self.count {
            usize::MAX
        } else {
            self.starts[chars as usize - 1] as usize + 1
        }
    }
}

// Decode and validate only the requested input window, in one pass. Most IME
// keys are ASCII or three-byte CJK; do not scan UTF-8 and then decode it again.
#[cfg(any(test, feature = "official", feature = "evo"))]
#[inline(always)]
pub(super) fn next_scalar(data: &[u8]) -> Option<(u32, usize)> {
    let first = *data.first()?;
    if first < 0x80 {
        return Some((first as u32, 1));
    }
    let b = *data.get(1)?;
    if b & 0xc0 != 0x80 {
        return None;
    }
    match first {
        0xc2..=0xdf => Some((((first & 0x1f) as u32) << 6 | (b & 0x3f) as u32, 2)),
        0xe0..=0xef => {
            let c = *data.get(2)?;
            if c & 0xc0 != 0x80 || (first == 0xe0 && b < 0xa0) || (first == 0xed && b >= 0xa0) {
                return None;
            }
            Some((
                ((first & 15) as u32) << 12 | ((b & 63) as u32) << 6 | (c & 63) as u32,
                3,
            ))
        }
        0xf0..=0xf4 => {
            let c = *data.get(2)?;
            let d = *data.get(3)?;
            if c & 0xc0 != 0x80
                || d & 0xc0 != 0x80
                || (first == 0xf0 && b < 0x90)
                || (first == 0xf4 && b >= 0x90)
            {
                return None;
            }
            Some((
                ((first & 7) as u32) << 18
                    | ((b & 63) as u32) << 12
                    | ((c & 63) as u32) << 6
                    | (d & 63) as u32,
                4,
            ))
        }
        _ => None,
    }
}
#[cfg(any(test, feature = "official", feature = "evo"))]
#[inline]
pub(super) fn encode_window(mut data: &[u8], limit: usize) -> Option<(Encoded, bool)> {
    let mut value = Encoded::empty();
    for _ in 0..limit {
        if data.is_empty() {
            break;
        }
        let (u, n) = next_scalar(data)?;
        value.push(u);
        data = &data[n..];
    }
    Some((value, data.is_empty()))
}
#[cfg(any(feature = "official", feature = "evo"))]
pub(super) fn suffix(s: &[u8], n: usize) -> Option<Encoded> {
    let mut p = s.len();
    for _ in 0..n {
        if p == 0 {
            break;
        }
        p -= 1;
        while p > 0 && s[p] & 0xc0 == 0x80 {
            p -= 1;
        }
    }
    let (v, whole) = encode_window(&s[p..], n)?;
    whole.then_some(v)
}
#[cfg(any(test, feature = "official", feature = "evo"))]
pub(super) fn prefix(s: &[u8], n: usize) -> Option<(Encoded, bool)> {
    encode_window(s, n)
}

pub fn encode(bytes: &[u8], output: &mut [u8]) -> usize {
    let Ok(text) = core::str::from_utf8(bytes) else {
        return usize::MAX;
    };
    let mut n = 0;
    for ch in text.chars() {
        let mut encoded = Encoded::empty();
        encoded.push(ch as u32);
        let Some(dst) = output.get_mut(n..n + encoded.len) else {
            return usize::MAX;
        };
        dst.copy_from_slice(encoded.bytes());
        n += encoded.len;
    }
    n
}

pub fn next_len(byte: u8) -> usize {
    if byte & 0x80 == 0 {
        1
    } else if byte & 0xf0 == 0xe0 {
        (byte & 0x0f) as usize + 1
    } else {
        2
    }
}

pub fn unicode_length(bytes: &[u8], limit: usize) -> usize {
    let mut p = 0;
    let mut n = 0;
    let end = limit.min(bytes.len());
    while p < end {
        p += next_len(bytes[p]);
        n += 1;
    }
    n
}
