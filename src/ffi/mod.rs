//! C ABI boundary for both native adapters. Pointer conversion and caller
//! lifetime contracts are kept here; model parsing and scoring live in core.
use crate::core::{
    EMPTY_SECTION, GrammarConfig, Match, ModelView, Section, Trie, encode, evo_exact_score,
    evo_query, lookup, next_len, query, unicode_length, validate_image, validate_model,
};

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
/// Non-null pointers must reference valid initialized data for the supplied
/// lengths. Units and cfg must be aligned; cfg must point to one GrammarConfig.
/// The C++ owners keep the data immutable and alive throughout the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rime_octagram_rust_query(
    units: *const u32,
    n_units: usize,
    context: *const u8,
    context_len: usize,
    word: *const u8,
    word_len: usize,
    rear: u8,
    cfg: *const GrammarConfig,
) -> f64 {
    if cfg.is_null() || !cfg.is_aligned() {
        return -12.0;
    }
    // SAFETY: configuration layout/lifetime are guaranteed by the C++ adapter.
    let cfg = unsafe { &*cfg };
    if units.is_null()
        || context.is_null()
        || word.is_null()
        || !units.is_aligned()
        || n_units > isize::MAX as usize / 4
        || context_len > isize::MAX as usize
        || word_len > isize::MAX as usize
    {
        return cfg.non_collocation_penalty;
    }
    // SAFETY: the adapter retains mapped file and string owners through the call.
    let (units, context, word) = unsafe {
        (
            borrow_trie(units, n_units),
            core::slice::from_raw_parts(context, context_len),
            core::slice::from_raw_parts(word, word_len),
        )
    };
    query(&units, context, word, rear != 0, cfg)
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
// EVO v2: safe section-aware scoring, with precedence by physical section order.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SectionView {
    pub array: *const u32,
    pub size: usize,
    pub constant: i32,
}
// ABI adapter validates lengths/alignment; callers own backing mmap and input strings.
unsafe fn with_evo<T>(
    views: *const SectionView,
    count: usize,
    ctx: *const u8,
    cl: usize,
    w: *const u8,
    wl: usize,
    f: impl FnOnce(&[Section<'_>], &[u8], &[u8]) -> T,
) -> Option<T> {
    if count > 64
        || views.is_null()
        || !views.is_aligned()
        || ctx.is_null()
        || w.is_null()
        || cl > isize::MAX as usize
        || wl > isize::MAX as usize
    {
        return None;
    }
    let views = unsafe { core::slice::from_raw_parts(views, count) };
    let c = unsafe { core::slice::from_raw_parts(ctx, cl) };
    let w = unsafe { core::slice::from_raw_parts(w, wl) };
    if let [v] = views {
        if v.array.is_null() || !v.array.is_aligned() || v.size > isize::MAX as usize / 4 {
            return None;
        }
        let section = Section {
            trie: unsafe { borrow_trie(v.array, v.size) },
            constant: v.constant,
        };
        return Some(f(core::slice::from_ref(&section), c, w));
    }
    let mut small = [const { EMPTY_SECTION }; 8];
    let mut large;
    let out = if count <= 8 {
        &mut small[..count]
    } else {
        large = [const { EMPTY_SECTION }; 64];
        &mut large[..count]
    };
    for (s, v) in out.iter_mut().zip(views) {
        if v.array.is_null() || !v.array.is_aligned() || v.size > isize::MAX as usize / 4 {
            return None;
        }
        *s = Section {
            trie: unsafe { borrow_trie(v.array, v.size) },
            constant: v.constant,
        };
    }
    Some(f(out, c, w))
}
/// Query the selected EVO model sections.
///
/// # Safety
/// Non-null views and cfg must point to aligned initialized SectionView
/// records and one GrammarConfig. Every section array must be aligned and
/// readable for its stated length; both input strings must be readable.
/// All owners must stay alive and immutable throughout the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rime_octagram_evo_query(
    views: *const SectionView,
    count: usize,
    ctx: *const u8,
    cl: usize,
    w: *const u8,
    wl: usize,
    rear: u8,
    cfg: *const GrammarConfig,
) -> f64 {
    if cfg.is_null() || !cfg.is_aligned() {
        return -12.;
    }
    let cfg = unsafe { &*cfg };
    if cl == 0 || wl == 0 || cfg.collocation_max_length <= 1 {
        return cfg.non_collocation_penalty;
    }
    unsafe {
        with_evo(views, count, ctx, cl, w, wl, |s, c, w| {
            evo_query(s, c, w, rear != 0, cfg)
        })
    }
    .unwrap_or(cfg.non_collocation_penalty)
}
/// Look up an exact EVO collocation.
///
/// # Safety
/// The inputs have the same validity requirements as rime_octagram_evo_query.
/// Non-null out must be aligned, writable for one f64, and disjoint from inputs.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rime_octagram_evo_exact(
    views: *const SectionView,
    count: usize,
    ctx: *const u8,
    cl: usize,
    w: *const u8,
    wl: usize,
    cfg: *const GrammarConfig,
    out: *mut f64,
) -> u8 {
    if cfg.is_null() || !cfg.is_aligned() || out.is_null() || !out.is_aligned() {
        return 0;
    }
    let cfg = unsafe { &*cfg };
    if ctx.is_null() || w.is_null() || cl > isize::MAX as usize || wl > isize::MAX as usize {
        return 0;
    }
    let Some(Some(score)) = (unsafe {
        with_evo(views, count, ctx, cl, w, wl, |s, c, w| {
            evo_exact_score(s, c, w, cfg)
        })
    }) else {
        return 0;
    };
    unsafe { out.write(score) };
    1
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let cfg = GrammarConfig {
            collocation_max_length: 3,
            collocation_min_length: 2,
            collocation_penalty: -1.,
            non_collocation_penalty: -10.,
            weak_collocation_penalty: -5.,
            rear_penalty: -3.,
        };
        let sections = [
            Section { trie, constant: -1 },
            Section {
                trie,
                constant: 30_000,
            },
        ];
        let views = sections.map(|s| SectionView {
            array: units.as_ptr(),
            size: units.len(),
            constant: s.constant,
        });
        for context in [b"a".as_slice(), b"z", b"", b"\xff"] {
            for word in [b"b".as_slice(), b"bc", b"z", b""] {
                for rear in [false, true] {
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
