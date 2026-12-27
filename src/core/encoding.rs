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
    fn push(&mut self, u: u32) {
        self.starts[self.count] = self.len as u8;
        write_scalar(u, |byte| self.put(byte));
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

// Both bounded encoders use precisely the same scalar-to-model byte mapping.
#[inline(always)]
fn write_scalar(mut u: u32, mut put: impl FnMut(u8)) {
    if u < 0x80 {
        put(if u == 0 { 0xe0 } else { u as u8 });
    } else if (0x4000..0xa000).contains(&u) {
        if u & 0xff == 0 {
            put(0xe1);
            put(((u >> 8) + 0x40) as u8);
        } else {
            put(((u >> 8) + 0x40) as u8);
            put(u as u8);
        }
    } else {
        let mut bits: i32 = 32;
        while bits > 0 && u & 0xfe00_0000 == 0 {
            bits -= 7;
            u <<= 7;
        }
        let mut n = (bits + 6) / 7;
        put(0xe0 | n as u8);
        while n > 0 {
            put((((u >> 25) & 0x7f) | 0x80) as u8);
            u <<= 7;
            n -= 1;
        }
    }
}

#[cfg(feature = "evo")]
pub(super) struct ExactKey {
    bytes: [u8; MAX_UNICODE * 8],
    len: usize,
}

#[cfg(feature = "evo")]
impl ExactKey {
    pub(super) fn bytes(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

/// Encode two independently bounded UTF-8 strings into one stack key.
/// Exact matching needs no character-boundary table.
#[cfg(feature = "evo")]
#[inline]
pub(super) fn encode_exact_pair(context: &[u8], word: &[u8], limit: usize) -> Option<ExactKey> {
    let mut key = ExactKey {
        bytes: [0; MAX_UNICODE * 8],
        len: 0,
    };
    for mut part in [context, word] {
        let mut count = 0;
        while !part.is_empty() {
            if count >= limit {
                return None;
            }
            let (u, n) = next_scalar(part)?;
            write_scalar(u, |byte| {
                key.bytes[key.len] = byte;
                key.len += 1;
            });
            part = &part[n..];
            count += 1;
        }
    }
    Some(key)
}

#[cfg(all(test, feature = "evo"))]
mod exact_tests {
    use super::*;
    #[test]
    fn exact_key_preserves_encoding() {
        for input in ["abc", "输入法", "A😀中é", "\0𠀀文", "abcdefghijk"] {
            for word in ["x", "世界", "𠀀A", "\0", "abcdefghijk"] {
                for n in 0..=MAX_UNICODE {
                    let expected = encode_window(input.as_bytes(), n)
                        .zip(encode_window(word.as_bytes(), n))
                        .and_then(|((c, cw), (w, ww))| {
                            (cw && ww).then(|| [c.bytes(), w.bytes()].concat())
                        });
                    let got = encode_exact_pair(input.as_bytes(), word.as_bytes(), n)
                        .map(|key| key.bytes().to_vec());
                    assert_eq!(got, expected);
                }
            }
        }
        assert!(encode_exact_pair(b"a", &[0xff], 8).is_none());
        assert!(encode_exact_pair(&[0xe4, 0xb8], b"a", 8).is_none());
    }
}
