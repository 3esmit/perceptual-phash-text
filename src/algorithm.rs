// SPDX-License-Identifier: GPL-3.0-or-later
//! Text winnowing based on pHash's ph_texthash and textkeys (pHash.cpp,
//! pHash.h, e5bdad184f88c6d0e43f188c634b5e2e10ab7779).
//! Copyright (C) 2008-2013 Aetilius, Inc. Evan Klinger and D Grant Starkweather.

use crate::prepare;

const KGRAM: usize = 50;
const WINDOW: usize = 100;

// Upper words of the keys used by pHash's ASCII filter. Every lower word
// is zero, so the outgoing key shifted left by KGRAM bits also vanishes.
const DIGITS: [u32; 10] = [
    0x11db7b56, 0xf3071964, 0x86a7a19a, 0x1607c18c, 0x3134ed36, 0xa9c93d68, 0xe3e648a8, 0x59510c22,
    0x106d881c, 0x05203b04,
];
const LETTERS: [u32; 26] = [
    0xd0949034, 0xaf28f1fc, 0xe9357686, 0x7b8481f6, 0x37404df4, 0xf343bd54, 0xeb8d8674, 0x25cd0bf6,
    0xe18d4a52, 0xa41ddba2, 0x6e947fcc, 0x9e9de00a, 0x47f38278, 0xc9376ef8, 0x4eb58f28, 0x7270caea,
    0x39e21fb0, 0x30022b7c, 0x46b750c2, 0x8e731912, 0x6a9fd3f2, 0x2b6b5eb8, 0xe8244d76, 0x1a696d50,
    0x20467932, 0x7ed56c1e,
];

// Zero marks bytes skipped by pHash. None of the 36 keys is zero.
const KEYS: [u32; 256] = {
    let mut table = [0; 256];
    let mut i = 0;
    while i < DIGITS.len() {
        table[b'0' as usize + i] = DIGITS[i];
        i += 1;
    }
    i = 0;
    while i < LETTERS.len() {
        table[b'a' as usize + i] = LETTERS[i];
        table[b'A' as usize + i] = LETTERS[i];
        i += 1;
    }
    table
};

struct Winnower {
    word: u32,
    count: u64,
    values: [u32; WINDOW],
    // The normalized stream can outgrow the input address space on 32-bit targets.
    offsets: [u64; WINDOW],
    best: usize,
    points: Vec<[u64; 2]>,
}

impl Winnower {
    fn new() -> Self {
        Self {
            word: 0,
            count: 0,
            values: [u32::MAX; WINDOW],
            offsets: [0; WINDOW],
            best: 0,
            points: Vec::new(),
        }
    }

    // Compare the high 32 bits directly and expand only emitted fingerprints.
    // Rescan only when the previous minimum leaves the circular window.
    #[inline]
    fn push(&mut self, key: u32, end: u64) {
        self.word = (self.word << 1) ^ key;
        self.count += 1;
        if self.count < KGRAM as u64 {
            return;
        }
        let slot = ((self.count - KGRAM as u64) % WINDOW as u64) as usize;
        let minimum = self.values[self.best];
        self.values[slot] = self.word;
        self.offsets[slot] = end;
        if self.word <= minimum {
            self.best = slot;
        } else if self.best == slot {
            // The newest slot wins on ties. Search older entries backwards.
            for i in (0..slot).rev().chain((slot + 1..WINDOW).rev()) {
                if self.values[i] < self.values[self.best] {
                    self.best = i;
                }
            }
        } else if self.count != (KGRAM + WINDOW - 1) as u64 {
            return;
        }
        if self.count >= (KGRAM + WINDOW - 1) as u64 {
            self.points.push([
                u64::from(self.values[self.best]) << 32,
                self.offsets[self.best],
            ]);
        }
    }
}

// Stop the first scan after three words so a rejected string never
// allocates a potentially large list of fingerprints.
fn unicode_fingerprint(input: &str) -> Option<Vec<[u64; 2]>> {
    let mut words = 0;
    let mut in_word = false;
    prepare::visit(input, |code| {
        words += usize::from(code != 0 && !in_word);
        in_word = code != 0;
        words < 3
    });
    if words < 3 {
        return None;
    }

    let mut w = Winnower::new();
    let mut end = 0;
    in_word = false;
    prepare::visit(input, |code| {
        if code == 0 {
            in_word = false;
            return true;
        }
        if !in_word {
            end += u64::from(end != 0);
            in_word = true;
        }
        if code <= 4 {
            end += u64::from(code);
        } else {
            end += 1;
            w.push(KEYS[code as usize], end);
        }
        true
    });
    Some(w.points)
}

fn simple(c: char) -> bool {
    matches!(c, '\0'..='\x7f' | 'À'..='ÿ')
}

fn is_word(c: char) -> bool {
    KEYS[c as usize] != 0 || matches!(c, '_' | 'À'..='Ö' | 'Ø'..='ö' | 'ø'..='ÿ')
}

pub(super) fn fingerprint(input: &str) -> Option<Vec<[u64; 2]>> {
    // Establish eligibility before allocating any output. A single long
    // repeated word could otherwise emit a discarded point for every byte.
    let mut in_word = false;
    let mut words = 0;
    for c in input.chars() {
        if !simple(c) {
            return unicode_fingerprint(input);
        }
        let next = is_word(c);
        if next && !in_word {
            words += 1;
            if words == 3 {
                break;
            }
        }
        in_word = next;
    }
    if words < 3 {
        return None;
    }

    // ASCII and U+00C0..U+00FF are already NFKC in strings made only
    // of this alphabet. No combining marks occur in that range. Fold
    // ASCII via KEYS and account for joined UTF-8 offsets in one pass.
    let mut w = Winnower::new();
    let mut end = 0;
    in_word = false;
    for c in input.chars() {
        if !simple(c) {
            // Normalization may compose with a preceding letter. Reprocess
            // the whole string with the full Unicode implementation.
            drop(w);
            return unicode_fingerprint(input);
        }
        if !is_word(c) {
            in_word = false;
            continue;
        }
        if !in_word {
            end += u64::from(end != 0);
            in_word = true;
        }
        let key = KEYS[c as usize];
        if key != 0 {
            end += 1;
            w.push(key, end);
        } else if c == 'ß' {
            // Full case folding expands sharp s into two ASCII characters.
            let s = KEYS[b's' as usize];
            w.push(s, end + 1);
            w.push(s, end + 2);
            end += 2;
        } else {
            end += c.len_utf8() as u64;
        }
    }
    Some(w.points)
}

#[cfg(test)]
mod tests {
    fn hash(input: &str) -> Vec<[u64; 2]> {
        let mut w = super::Winnower::new();
        for (i, b) in input.bytes().enumerate() {
            let key = super::KEYS[b as usize];
            if key != 0 {
                w.push(key, i as u64 + 1);
            }
        }
        w.points
    }

    // Reference vectors from engine.native_text using the pinned libpHash.
    #[test]
    fn requires_full_window_and_keeps_rightmost_ties() {
        assert!(hash(&"a".repeat(148)).is_empty());
        let value = 12_714_664_416_772_096_000;
        assert_eq!(
            hash(&"a".repeat(151)),
            [[value, 149], [value, 150], [value, 151]]
        );
    }

    #[test]
    fn first_kgram_can_win_then_expire() {
        let text = format!("{}00014{}", "a".repeat(45), "b".repeat(104));
        assert_eq!(
            hash(&text),
            [
                [957_754_849_192_050_688, 50],
                [1_362_250_187_614_978_048, 76]
            ]
        );
    }

    #[test]
    fn skipped_bytes_still_count_toward_positions() {
        let text = (0..60)
            .map(|i| format!("ação {i} luz"))
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(
            hash(&text),
            [
                [90_296_877_035_028_480, 192],
                [28_810_236_894_642_176, 339],
                [75_476_645_703_581_696, 516],
                [53_136_682_551_083_008, 556],
                [165_385_695_781_715_968, 727],
            ]
        );
    }

    // Direct, independent window scan over the fully prepared text.
    fn scan(input: &str) -> Option<Vec<[u64; 2]>> {
        use super::{KEYS, KGRAM, WINDOW};
        use perceptual_core::text;
        text::with_words(input, |words| {
            let mut word = 0u32;
            let hashes: Vec<_> = words
                .join(" ")
                .bytes()
                .enumerate()
                .filter_map(|(i, b)| {
                    let key = KEYS[b as usize];
                    if key == 0 {
                        return None;
                    }
                    word = (word << 1) ^ key;
                    Some([u64::from(word) << 32, (i + 1) as u64])
                })
                .skip(KGRAM - 1)
                .collect();
            let mut points: Vec<_> = hashes
                .windows(WINDOW)
                .map(|window| *window.iter().rev().min_by_key(|p| p[0]).unwrap())
                .collect();
            points.dedup();
            points
        })
    }

    #[test]
    fn streamed_positions_match_full_unicode_preparation_and_window_scan() {
        let latin: String = ('\0'..='\x7f').chain('À'..='ÿ').collect();
        for input in [
            latin.repeat(15),
            " º_µ  ﬁ Ａß ÁgUa — é 123".repeat(50),
            " a×b÷c___d  Straße ẞ".repeat(50),
            " a×b÷c___d  Straße ÀÇÙ".repeat(50),
            format!("{}e\u{301} a b {}", "a a a ".repeat(100), "7".repeat(350)),
            "9".repeat(500),
            "x y ".to_owned() + &"8".repeat(500),
        ] {
            assert_eq!(super::fingerprint(&input), scan(&input));
        }
    }

    #[test]
    fn normalizes_before_folding_and_keeps_segments_together() {
        assert_eq!(super::fingerprint("a b \u{037a}"), Some(vec![]));
        assert_eq!(super::fingerprint("a \u{1fb7}"), Some(vec![]));
        for prefix in [
            "ǰ a ",
            "e\u{301}\u{323} c ",
            "각 a ",
            "ㄱㅏ b ",
            "æ\u{301} ᾷ ß ",
            "\u{301}\u{323} x y ",
            "⅔ ﬃ Ａ ",
        ] {
            let input = format!("{prefix}{}", "123ab".repeat(75));
            assert_eq!(super::fingerprint(&input), scan(&input), "{prefix}");
        }
    }

    #[test]
    fn retains_offsets_beyond_four_gibibytes() {
        let mut w = super::Winnower::new();
        let start = u64::from(u32::MAX);
        for i in 1..=149 {
            w.push(super::KEYS[b'a' as usize], start + i);
        }
        assert_eq!(w.points[0][1], start + 149);
    }
}
