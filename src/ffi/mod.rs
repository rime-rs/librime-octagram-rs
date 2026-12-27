//! C ABI boundary for both native adapters. Pointer conversion and caller
//! lifetime contracts are kept here; model parsing and scoring live in core.
use crate::core::{
    Match, ModelView, Trie, encode, lookup, next_len, unicode_length, validate_image,
    validate_model,
};

#[cfg(feature = "evo")]
mod evo;
#[cfg(feature = "official")]
mod official;

/// # Safety
/// The backing native-endian u32 slice is aligned, readable and immutable for the entire borrow.
unsafe fn borrow_trie<'a>(array: *const u32, size: usize) -> Trie<'a> {
    Trie::new(unsafe { core::slice::from_raw_parts(array, size) })
}
/// Check the basic model-image shape without reading the entire mapped index.
///
/// # Safety
/// A non-null array must address len initialized readable bytes for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rime_octagram_yada_validate(array: *const u8, len: usize) -> u8 {
    if array.is_null() || len > isize::MAX as usize {
        return 0;
    }
    let data = unsafe { core::slice::from_raw_parts(array, len) };
    validate_image(data) as u8
}
/// # Safety
/// A non-null source must point to len readable initialized bytes and out
/// must reference one aligned writable ModelView, disjoint from the source.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rime_octagram_rust_model(
    data: *const u8,
    len: usize,
    out: *mut ModelView,
) -> u8 {
    if data.is_null() || out.is_null() || !out.is_aligned() || len > isize::MAX as usize {
        return 0;
    }
    // SAFETY: mapped file lifetime and output ownership are guaranteed by adapter.
    let bytes = unsafe { core::slice::from_raw_parts(data, len) };
    let Some(view) = validate_model(bytes) else {
        return 0;
    };
    unsafe {
        out.write(view);
    }
    1
}
/// # Safety
/// Non-null array and strings must be valid for their lengths and array
/// naturally aligned. Results must point to eight aligned writable Match
/// elements, disjoint from the read-only input buffers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rime_octagram_rust_lookup(
    array: *const u32,
    size: usize,
    context: *const u8,
    clen: usize,
    word: *const u8,
    wlen: usize,
    results: *mut Match,
) -> i32 {
    if array.is_null()
        || !array.is_aligned()
        || context.is_null()
        || word.is_null()
        || results.is_null()
        || !results.is_aligned()
        || size > isize::MAX as usize / 4
        || clen > isize::MAX as usize
        || wlen > isize::MAX as usize
    {
        return 0;
    }
    let (a, c, w) = unsafe {
        (
            borrow_trie(array, size),
            core::slice::from_raw_parts(context, clen),
            core::slice::from_raw_parts(word, wlen),
        )
    };
    let mut index = 0;
    lookup(&a, c, w, |item| {
        // SAFETY: lookup calls the closure at most eight times.
        unsafe { results.add(index).write(item) };
        index += 1;
    })
}

/// # Safety
/// Non-null input and output must be valid disjoint initialized byte buffers
/// for their stated sizes, readable and writable respectively.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rime_octagram_rust_encode(
    data: *const u8,
    len: usize,
    out: *mut u8,
    cap: usize,
) -> usize {
    if data.is_null() || out.is_null() || len > isize::MAX as usize || cap > isize::MAX as usize {
        return usize::MAX;
    }
    let bytes = unsafe { core::slice::from_raw_parts(data, len) };
    let output = unsafe { core::slice::from_raw_parts_mut(out, cap) };
    encode(bytes, output)
}
#[unsafe(no_mangle)]
pub extern "C" fn rime_octagram_rust_next_len(byte: u8) -> usize {
    next_len(byte)
}
/// # Safety
/// A non-null encoded pointer must be readable for size initialized bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rime_octagram_rust_unicode_length(
    encoded: *const u8,
    size: usize,
    limit: usize,
) -> usize {
    if encoded.is_null() || size > isize::MAX as usize {
        return 0;
    }
    let bytes = unsafe { core::slice::from_raw_parts(encoded, size) };
    unicode_length(bytes, limit)
}
#[cfg(test)]
mod tests {
    #[cfg(feature = "evo")]
    use super::evo::*;
    #[cfg(feature = "official")]
    use super::official::*;
    use super::*;
    #[cfg(any(feature = "official", feature = "evo"))]
    use crate::core::GrammarConfig;
    #[cfg(feature = "official")]
    use crate::core::query;
    #[cfg(feature = "evo")]
    use crate::core::{Section, evo_exact_score, evo_query};

    #[cfg(feature = "evo")]
    #[test]
    fn exact_rejects_invalid_section_without_touching_output() {
        let bytes = yada::builder::DoubleArrayBuilder::build_dawg(&[("ab", 20_000)]).unwrap();
        let units: Vec<_> = bytes
            .chunks_exact(4)
            .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
            .collect();
        let cfg = GrammarConfig {
            collocation_max_length: 3,
            collocation_min_length: 2,
            collocation_penalty: -1.,
            non_collocation_penalty: -10.,
            weak_collocation_penalty: -5.,
            rear_penalty: -3.,
        };
        let invalid = SectionView {
            array: core::ptr::null(),
            size: 1,
            constant: -1,
        };
        let valid = SectionView {
            array: units.as_ptr(),
            size: units.len(),
            constant: -1,
        };
        let mut out = f64::NAN;
        for views in [[invalid, valid], [valid, invalid]] {
            let found = unsafe {
                rime_octagram_evo_exact(
                    views.as_ptr(),
                    views.len(),
                    b"a".as_ptr(),
                    1,
                    b"b".as_ptr(),
                    1,
                    &cfg,
                    &mut out,
                )
            };
            assert_eq!(found, 0);
            assert!(out.is_nan());
        }
    }

    #[test]
    fn native_boundary_matches_safe_core() {
        let bytes = yada::builder::DoubleArrayBuilder::build_dawg(&[
            ("ab", 20_000),
            ("abc", 40_000),
            ("b$", 50_000),
        ])
        .unwrap();
        let units: Vec<_> = bytes
            .chunks_exact(4)
            .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
            .collect();
        let trie = Trie::new(&units);
        #[cfg(any(feature = "official", feature = "evo"))]
        let cfg = GrammarConfig {
            collocation_max_length: 3,
            collocation_min_length: 2,
            collocation_penalty: -1.,
            non_collocation_penalty: -10.,
            weak_collocation_penalty: -5.,
            rear_penalty: -3.,
        };
        #[cfg(feature = "evo")]
        let sections = [
            Section { trie, constant: -1 },
            Section {
                trie,
                constant: 30_000,
            },
        ];
        #[cfg(feature = "evo")]
        let views = sections.map(|s| SectionView {
            array: units.as_ptr(),
            size: units.len(),
            constant: s.constant,
        });
        #[cfg(any(feature = "official", feature = "evo"))]
        for context in [b"a".as_slice(), b"z", b"", b"\xff"] {
            for word in [b"b".as_slice(), b"bc", b"z", b""] {
                for rear in [false, true] {
                    #[cfg(feature = "official")]
                    {
                        let native = unsafe {
                            rime_octagram_rust_query(
                                units.as_ptr(),
                                units.len(),
                                context.as_ptr(),
                                context.len(),
                                word.as_ptr(),
                                word.len(),
                                rear as u8,
                                &cfg,
                            )
                        };
                        assert_eq!(
                            native.to_bits(),
                            query(&trie, context, word, rear, &cfg).to_bits()
                        );
                    }
                    #[cfg(feature = "evo")]
                    for count in [1, 2] {
                        let native = unsafe {
                            rime_octagram_evo_query(
                                views.as_ptr(),
                                count,
                                context.as_ptr(),
                                context.len(),
                                word.as_ptr(),
                                word.len(),
                                rear as u8,
                                &cfg,
                            )
                        };
                        assert_eq!(
                            native.to_bits(),
                            evo_query(&sections[..count], context, word, rear, &cfg).to_bits()
                        );
                    }
                }
                #[cfg(feature = "evo")]
                for count in [1, 2] {
                    let mut score = f64::NAN;
                    let found = unsafe {
                        rime_octagram_evo_exact(
                            views.as_ptr(),
                            count,
                            context.as_ptr(),
                            context.len(),
                            word.as_ptr(),
                            word.len(),
                            &cfg,
                            &mut score,
                        )
                    };
                    assert_eq!(
                        (found != 0).then(|| score.to_bits()),
                        evo_exact_score(&sections[..count], context, word, &cfg).map(f64::to_bits)
                    );
                }
            }
        }
        let mut matched = [Match {
            value: -1,
            length: 0,
        }; 8];
        let count = unsafe {
            rime_octagram_rust_lookup(
                units.as_ptr(),
                units.len(),
                b"a".as_ptr(),
                1,
                b"bc".as_ptr(),
                2,
                matched.as_mut_ptr(),
            )
        };
        let mut safe = Vec::new();
        let safe_count = lookup(&trie, b"a", b"bc", |m| safe.push((m.value, m.length)));
        assert_eq!(count, safe_count);
        assert_eq!(
            safe,
            matched[..safe.len()]
                .iter()
                .map(|m| (m.value, m.length))
                .collect::<Vec<_>>()
        );
    }
}
