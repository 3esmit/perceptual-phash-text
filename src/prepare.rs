//! Unicode 16 NFKC followed by full case folding. A symbol is emitted only
//! when the next character cannot affect normalization of its segment.
use crate::symbol::{encode, DOUBLE_S, EXPAND, JOIN};
use caseless::Caseless;
use unicode_normalization::{char::compose, UnicodeNormalization};

fn action(c: char) -> u8 {
    const INDEX: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/index.bin"));
    const CLASSES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/classes.bin"));
    let n = c as usize;
    if c.is_ascii() {
        return CLASSES[n];
    }
    CLASSES[usize::from(INDEX[n >> 8]) * 256 + (n & 255)]
}

fn segment(s: &str, push: &mut impl FnMut(u8) -> bool) -> bool {
    // A canonical pair and its composition have identical NFKC. Use the
    // scalar table if the composed form has a single output symbol.
    let mut chars = s.chars();
    if let (Some(a), Some(b), None) = (chars.next(), chars.next(), chars.next()) {
        if let Some(code) = compose(a, b).map(action).filter(|&code| code < DOUBLE_S) {
            return push(code);
        }
    }
    s.nfkc().default_case_fold().all(|ch| push(encode(ch)))
}

// A false return from the visitor ends the scan early.
pub fn visit(s: &str, mut push: impl FnMut(u8) -> bool) {
    let mut iter = s.char_indices();
    let Some((mut start, c)) = iter.next() else {
        return;
    };
    let mut op = action(c);
    loop {
        let next = iter.next();
        let code = next.map_or(0, |(_, ch)| action(ch));
        if code == JOIN {
            op = EXPAND;
            continue;
        }
        let more = match op {
            JOIN | EXPAND => {
                let end = next.map_or(s.len(), |(i, _)| i);
                segment(&s[start..end], &mut push)
            }
            DOUBLE_S => push(b's') && push(b's'),
            _ => push(op),
        };
        if !more {
            return;
        }
        let Some((i, _)) = next else { return };
        start = i;
        op = code;
    }
}
