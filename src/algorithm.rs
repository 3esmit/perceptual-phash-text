// SPDX-License-Identifier: GPL-3.0-or-later
//! Text winnowing based on pHash's ph_texthash and textkeys (pHash.cpp,
//! pHash.h, e5bdad184f88c6d0e43f188c634b5e2e10ab7779).
//! Copyright (C) 2008-2013 Aetilius, Inc. Evan Klinger and D Grant Starkweather.

use std::collections::VecDeque;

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

/// Return [fingerprint, exclusive UTF-8 byte end] for normalized, space-joined tokens.
pub fn hash(normalized: &str) -> Vec<[u64; 2]> {
    let mut points = Vec::new();
    let mut minima = VecDeque::<(usize, [u64; 2])>::with_capacity(WINDOW);
    let mut word = 0u32;
    let mut count = 0;
    for (offset, byte) in normalized.bytes().enumerate() {
        let key = match byte.to_ascii_lowercase() {
            d @ b'0'..=b'9' => DIGITS[usize::from(d - b'0')],
            c @ b'a'..=b'z' => LETTERS[usize::from(c - b'a')],
            _ => continue,
        };
        word = (word << 1) ^ key;
        count += 1;
        if count < KGRAM {
            continue;
        }

        // Slide by accepted characters, keeping the rightmost minimum on ties.
        if minima.front().is_some_and(|(pos, _)| count - pos >= WINDOW) {
            minima.pop_front();
        }
        let value = u64::from(word) << 32;
        while minima.back().is_some_and(|(_, point)| point[0] >= value) {
            minima.pop_back();
        }
        minima.push_back((count, [value, (offset + 1) as u64]));
        if count >= KGRAM + WINDOW - 1 {
            let point = minima[0].1;
            if points.last() != Some(&point) {
                points.push(point);
            }
        }
    }
    points
}

#[cfg(test)]
mod tests {
    use super::hash;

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
}
