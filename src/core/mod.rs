//! Native-format Darts-clone read-only lookup and Octagram scoring.
//! Derived from lotem/librime-octagram and amzxyz/librime-evo-octagram
//! (BSD-3-Clause; see licenses/BSD-3-Clause.txt). No allocation on the query path.
#![forbid(unsafe_code)]

mod encoding;
mod lookup;
mod model;
#[cfg(any(feature = "official", feature = "evo"))]
mod scoring;

pub type Trie<'a> = yada::native::NativeDoubleArray<'a>;
pub const MAX_UNICODE: usize = 8;

pub use encoding::{encode, next_len, unicode_length};
pub use lookup::{Match, lookup};
pub use model::{ModelView, validate_image, validate_model};
#[cfg(any(feature = "official", feature = "evo"))]
pub use scoring::GrammarConfig;
#[cfg(feature = "official")]
pub use scoring::query;
#[cfg(feature = "evo")]
pub(crate) use scoring::{EMPTY_SECTION, evo_exact_score_iter};
#[cfg(feature = "evo")]
pub use scoring::{Section, evo_exact, evo_exact_score, evo_query};

#[cfg(test)]
mod tests {
    use super::encoding::{next_scalar, prefix};
    #[cfg(any(feature = "official", feature = "evo"))]
    use super::*;
    #[cfg(any(feature = "official", feature = "evo"))]
    #[test]
    fn released_yada_builds_and_scores_enabled_paths() {
        let entries = [("ab", 20_000), ("b$", 50_000)];
        let bytes = yada::builder::DoubleArrayBuilder::build_dawg(&entries).unwrap();
        let units: Vec<_> = bytes
            .chunks_exact(4)
            .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
            .collect();
        let trie = Trie::new(&units);
        let cfg = GrammarConfig {
            collocation_max_length: 3,
            collocation_min_length: 2,
            collocation_penalty: -1.,
            non_collocation_penalty: -10.,
            weak_collocation_penalty: -5.,
            rear_penalty: -3.,
        };
        #[cfg(feature = "official")]
        {
            assert_eq!(query(&trie, b"a", b"b", false, &cfg), 1.);
            assert_eq!(query(&trie, b"a", b"b", true, &cfg), 2.);
            assert_eq!(query(&trie, b"x", b"z", false, &cfg), -10.);
        }
        #[cfg(feature = "evo")]
        {
            let sections = [Section { trie, constant: -1 }];
            assert_eq!(evo_exact(&sections, b"a", b"b"), 20_000);
            assert_eq!(evo_query(&sections, b"a", b"b", false, &cfg), 1.);
            let overridden = [
                sections[0],
                Section {
                    trie,
                    constant: 30_000,
                },
            ];
            assert_eq!(evo_exact(&overridden, b"a", b"b"), 30_000);
            assert_eq!(evo_query(&overridden, b"a", b"b", false, &cfg), 2.);
        }
    }

    #[test]
    fn utf8_scalar_decoder_matches_std() {
        for u in 0..=0x10ffff {
            if let Some(ch) = char::from_u32(u) {
                let mut b = [0u8; 4];
                let valid = ch.encode_utf8(&mut b);
                assert_eq!(next_scalar(valid.as_bytes()), Some((u, valid.len())));
            }
        }
        for bytes in [
            &[0xc0, 0x80][..],
            &[0xe0, 0x80, 0x80],
            &[0xed, 0xa0, 0x80],
            &[0xf4, 0x90, 0x80, 0x80],
            &[0xf5, 0x80, 0x80, 0x80],
            &[0xe4, 0xb8],
            &[0x80],
        ] {
            assert!(next_scalar(bytes).is_none());
        }
    }
    #[test]
    fn bounded_encoding_and_thresholds_match_count() {
        for input in ["abc", "输入法", "A😀中é", "\0𠀀文", "abcdefghijk"] {
            for n in 0..=8 {
                let (w, whole) = prefix(input.as_bytes(), n).unwrap();
                assert_eq!(w.count, n.min(input.chars().count()));
                assert_eq!(whole, n >= input.chars().count());
                for len in 0..=w.len {
                    let count = w.starts[..w.count]
                        .iter()
                        .filter(|&&p| (p as usize) < len)
                        .count();
                    for need in 0..=9 {
                        assert_eq!(len >= w.min_prefix_bytes(need), count >= need as usize);
                    }
                }
            }
        }
    }
}
