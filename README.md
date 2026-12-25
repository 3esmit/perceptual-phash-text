# perceptual-phash-text

Rust implementation of libpHash text winnowing for locating shared passages.

## Usage

Add the library to a Rust project with Cargo.

```sh
cargo add --git https://github.com/3esmit/perceptual-phash-text.git perceptual-phash-text
```

```rust
let text = "A sequence of words repeated across the document. ".repeat(8);
let signature = perceptual_phash_text::hash(&text);
assert!(signature.is_some());
```

Pass UTF-8 text as `&str`. The function applies NFKC normalization and Unicode case folding, then groups letters, numbers and underscores into words. Fewer than three words yield `None`.

The `Option<Vec<[u64; 2]>>` holds pairs of fingerprint and exclusive UTF-8 byte end offset in the normalized words joined by single spaces. Compare runs of matching fingerprints and use the offsets to locate passages.

The algorithm considers ASCII letters and digits in groups of 50, retaining the rightmost minimum in a window of 100 hashes. With at least three words but fewer than 149 accepted characters, the result is `Some` with an empty vector.

## Development

Run `cargo test --all-features` with Rust 1.90 or later. This library can be built and used independently of PhotoPrism.

## References

- <https://github.com/aetilius/pHash/tree/e5bdad184f88c6d0e43f188c634b5e2e10ab7779/src>

## Origin and license

Extracted from the Rust similarity implementation in `3esmit/photoprism` at `cf2593cf24a7f5633393ce2afda87690086749eb`. See [AGPL-3.0-or-later](LICENSE).

The original [algorithm](src/algorithm.rs) retains its [GPL-3.0-or-later](GPL-3.txt) license and copyright notice.
