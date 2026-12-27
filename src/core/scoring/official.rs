use super::{GrammarConfig, VALUE_SCALE};
use crate::core::encoding::{prefix, suffix};
use crate::core::{MAX_UNICODE, Trie};

#[inline]
fn value(u: u32) -> f64 {
    u as f64 / VALUE_SCALE
}

pub fn query(
    units: &Trie<'_>,
    context: &[u8],
    word: &[u8],
    rear: bool,
    cfg: &GrammarConfig,
) -> f64 {
    let mut result = cfg.non_collocation_penalty;
    if context.is_empty() {
        return result;
    }
    let n = cfg
        .collocation_max_length
        .saturating_sub(1)
        .clamp(0, MAX_UNICODE as i32) as usize;
    let Some(ctx) = suffix(context, n) else {
        return result;
    };
    let Some((w, whole_word)) = prefix(word, n) else {
        return result;
    };
    for i in 0..ctx.count {
        let nctx = ctx.count - i;
        let threshold = w.min_prefix_bytes(cfg.collocation_min_length.saturating_sub(nctx as i32));
        let c = &ctx.bytes()[ctx.starts[i] as usize..];
        let mut score = result;
        if units
            .visit_prefixes_after(c, w.bytes(), MAX_UNICODE, |len, raw| {
                let penalty = if len >= threshold || (i == 0 && len == w.len) {
                    cfg.collocation_penalty
                } else {
                    cfg.weak_collocation_penalty
                };
                let candidate = value(raw) + penalty;
                if candidate > score {
                    score = candidate;
                }
            })
            .is_some()
        {
            result = score;
        }
    }
    if rear && whole_word {
        if let Some(raw) = units.exact_match_after(w.bytes(), b"$") {
            let candidate = value(raw) + cfg.rear_penalty;
            if candidate > result {
                result = candidate;
            }
        }
    }
    result
}
