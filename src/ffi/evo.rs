use super::borrow_trie;
use crate::core::{EMPTY_SECTION, GrammarConfig, Section, evo_exact_score_iter, evo_query};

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
    if count > 64
        || views.is_null()
        || !views.is_aligned()
        || ctx.is_null()
        || w.is_null()
        || cl > isize::MAX as usize
        || wl > isize::MAX as usize
    {
        return 0;
    }
    // SAFETY: as with with_evo, the adapter retains all backing buffers.
    let views = unsafe { core::slice::from_raw_parts(views, count) };
    if views
        .iter()
        .any(|v| v.array.is_null() || !v.array.is_aligned() || v.size > isize::MAX as usize / 4)
    {
        return 0;
    }
    let c = unsafe { core::slice::from_raw_parts(ctx, cl) };
    let word = unsafe { core::slice::from_raw_parts(w, wl) };
    let sections = views.iter().map(|v| Section {
        // SAFETY: every array passed the above structural checks and the
        // caller keeps it alive and immutable for the entire query.
        trie: unsafe { borrow_trie(v.array, v.size) },
        constant: v.constant,
    });
    let Some(score) = evo_exact_score_iter(sections, c, word, cfg) else {
        return 0;
    };
    unsafe { out.write(score) };
    1
}
