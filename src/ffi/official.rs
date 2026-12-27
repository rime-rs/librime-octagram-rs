use super::borrow_trie;
use crate::core::{GrammarConfig, query};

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
