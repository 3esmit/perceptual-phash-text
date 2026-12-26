#![forbid(unsafe_code)]

// Derive the scalar fast path from the same Unicode data as the full
// normalization path. Nothing is downloaded, and no host locale is used.
#[path = "src/symbol.rs"]
mod symbol;

use caseless::Caseless;
use std::{collections::BTreeMap, env, fs, path::PathBuf};
use symbol::{encode, DOUBLE_S, EXPAND, JOIN};
use unicode_general_category::{get_general_category, GeneralCategory};
use unicode_normalization::{
    char::{canonical_combining_class, decompose_compatible},
    is_nfkc_quick, IsNormalized, UnicodeNormalization,
};

fn classify(n: u32) -> u8 {
    let Some(c) = char::from_u32(n) else { return 0 };
    if matches!(
        get_general_category(c),
        GeneralCategory::Unassigned | GeneralCategory::PrivateUse
    ) {
        return 0;
    }

    // A boundary before the scalar is safe if its first NFKD character
    // starts a new combining sequence and cannot compose backwards.
    // Testing the decomposed character also covers compatibility Jamo.
    let mut lead = None;
    decompose_compatible(c, |ch| {
        lead.get_or_insert(ch);
    });
    let lead = lead.unwrap();
    if canonical_combining_class(lead) != 0
        || is_nfkc_quick(std::iter::once(lead)) != IsNormalized::Yes
    {
        return JOIN;
    }

    let mut folded = c.nfkc().default_case_fold();
    let first = folded.next().unwrap();
    match folded.next() {
        None => encode(first),
        Some('s') if first == 's' && folded.next().is_none() => DOUBLE_S,
        _ => EXPAND,
    }
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/symbol.rs");
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    // Store identical 256-code-point pages once. Unicode 16 needs 147
    // distinct pages. The first page covers all Latin-1 characters.
    let mut pages = BTreeMap::new();
    let mut data = Vec::new();
    let mut index = Vec::new();
    for base in (0..0x110000).step_by(256) {
        let page: [u8; 256] = std::array::from_fn(|i| classify(base + i as u32));
        let block = pages.entry(page).or_insert_with(|| {
            let offset = data.len() / 256;
            data.extend_from_slice(&page);
            u8::try_from(offset).expect("Unicode page index exceeds one byte")
        });
        index.push(*block);
    }
    fs::write(dir.join("index.bin"), index).unwrap();
    fs::write(dir.join("classes.bin"), data).unwrap();
}
