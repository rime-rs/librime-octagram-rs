use super::{MAX_UNICODE, Trie};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Match {
    pub value: i32,
    pub length: usize,
}

// Use a borrowed zero-copy Yada trie. The C++ owner validates its image once
// during Load (or provides a valid image produced by Darts-clone Build).
// Fixed query windows fit on the stack; direct public Lookup also accepts longer keys.
fn prefixes(
    trie: &Trie<'_>,
    context: &[u8],
    word: &[u8],
    limit: usize,
    mut visit: impl FnMut(usize, u32),
) -> usize {
    let mut count = 0;
    trie.visit_prefixes_after(context, word, usize::MAX, |len, v| {
        if count < limit {
            visit(len, v);
        }
        count += 1;
    })
    .unwrap_or(0)
}

/// Visit up to eight prefix matches and return the total number of matches.
/// The caller may write each match to any safe destination.
pub fn lookup(trie: &Trie<'_>, context: &[u8], word: &[u8], mut visit: impl FnMut(Match)) -> i32 {
    if context.contains(&0) {
        return 0;
    }
    let word = word.split(|b| *b == 0).next().unwrap_or(&[]);
    let total = prefixes(trie, context, word, MAX_UNICODE, |length, v| {
        visit(Match {
            value: (v & 0x7fff_ffff) as i32,
            length,
        });
    });
    total.min(i32::MAX as usize) as i32
}
