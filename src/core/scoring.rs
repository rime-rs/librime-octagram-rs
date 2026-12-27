use super::encoding::{encode_window, prefix, suffix};
use super::{MAX_UNICODE, Trie};

const VALUE_SCALE: f64 = 10000.0;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct GrammarConfig {
    pub collocation_max_length: i32,
    pub collocation_min_length: i32,
    pub collocation_penalty: f64,
    pub non_collocation_penalty: f64,
    pub weak_collocation_penalty: f64,
    pub rear_penalty: f64,
}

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

#[derive(Clone, Copy)]
pub struct Section<'a> {
    pub trie: Trie<'a>,
    pub constant: i32,
}
pub(crate) const EMPTY_SECTION: Section<'static> = Section {
    trie: Trie::new(&[]),
    constant: -1,
};
pub fn evo_exact(sections: &[Section<'_>], context: &[u8], word: &[u8]) -> i32 {
    for s in sections.iter().rev() {
        if let Some(v) = s.trie.exact_match_after(context, word) {
            return if s.constant >= 0 {
                s.constant
            } else {
                v as i32
            };
        }
    }
    -1
}
pub fn evo_query(
    sections: &[Section<'_>],
    context: &[u8],
    word: &[u8],
    rear: bool,
    cfg: &GrammarConfig,
) -> f64 {
    let mut result = cfg.non_collocation_penalty;
    if context.is_empty() || word.is_empty() || cfg.collocation_max_length <= 1 {
        return result;
    }
    let n = (cfg.collocation_max_length - 1).min(8) as usize;
    let Some(ctx) = suffix(context, n) else {
        return result;
    };
    let Some((w, whole_word)) = prefix(word, n) else {
        return result;
    };
    for i in 0..ctx.count {
        let count = ctx.count - i;
        let threshold = w.min_prefix_bytes(cfg.collocation_min_length.saturating_sub(count as i32));
        let c = &ctx.bytes()[ctx.starts[i] as usize..];
        if let [section] = sections {
            let mut score = result;
            if section
                .trie
                .visit_prefixes_after(c, w.bytes(), 8, |len, v| {
                    let penalty = if len >= threshold || (i == 0 && len == w.len) {
                        cfg.collocation_penalty
                    } else {
                        cfg.weak_collocation_penalty
                    };
                    let value = if section.constant >= 0 {
                        section.constant as u32
                    } else {
                        v
                    };
                    let candidate = value as f64 / VALUE_SCALE + penalty;
                    if candidate > score {
                        score = candidate;
                    }
                })
                .is_some()
            {
                result = score;
            }
            continue;
        }
        // Only the last physical section that matches a prefix owns its score.
        // Keep the current partial result local until the visited trie is valid.
        let mut seen = 0u64;
        for section in sections.iter().rev() {
            let mut next_seen = seen;
            let mut score = result;
            let valid = section
                .trie
                .visit_prefixes_after(c, w.bytes(), 8, |len, v| {
                    let bit = 1u64 << len;
                    if next_seen & bit != 0 {
                        return;
                    }
                    next_seen |= bit;
                    let penalty = if len >= threshold || (i == 0 && len == w.len) {
                        cfg.collocation_penalty
                    } else {
                        cfg.weak_collocation_penalty
                    };
                    let value = if section.constant >= 0 {
                        section.constant as u32
                    } else {
                        v
                    };
                    let candidate = value as f64 / VALUE_SCALE + penalty;
                    if candidate > score {
                        score = candidate;
                    }
                });
            if valid.is_some() {
                seen = next_seen;
                result = score;
            }
        }
    }
    if rear && whole_word {
        let v = evo_exact(sections, w.bytes(), b"$");
        if v >= 0 {
            let score = v as f64 / VALUE_SCALE + cfg.rear_penalty;
            if score > result {
                result = score;
            }
        }
    }
    result
}

/// Score an exact, bounded UTF-8 collocation in the selected EVO sections.
pub fn evo_exact_score(
    sections: &[Section<'_>],
    context: &[u8],
    word: &[u8],
    cfg: &GrammarConfig,
) -> Option<f64> {
    let n = cfg.collocation_max_length.saturating_sub(1).clamp(0, 8) as usize;
    if n == 0
        || context.is_empty()
        || word.is_empty()
        || context.len() > n * 4
        || word.len() > n * 4
    {
        return None;
    }
    let (Some((ec, true)), Some((ew, true))) = (encode_window(context, n), encode_window(word, n))
    else {
        return None;
    };
    let value = evo_exact(sections, ec.bytes(), ew.bytes());
    (value >= 0).then(|| value as f64 / VALUE_SCALE + cfg.collocation_penalty)
}
