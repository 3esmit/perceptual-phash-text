# phash-text

Version 0.1.0

Rust implementation of libpHash text winnowing for locating shared passages.

| Reference | Median time saved | Speedup range | Rust faster | Exact matches |
| --- | ---: | ---: | ---: | ---: |
| Python 3.14 + pHash | **89.12%** | 6.48×–14.18× | 4/4 | 4/4 |

Each case counts equally in the median. [See per-input timings and resource use](#performance).

## Usage

Add the library to a Rust project with Cargo.

```sh
cargo add --git https://github.com/3esmit/rust-phash-text.git --branch main phash-text
```

```rust
let text = "A sequence of words repeated across the document. ".repeat(8);
let signature = phash_text::hash(&text);
assert!(signature.is_some());
```

Pass UTF-8 text as `&str`. The function applies NFKC normalization and Unicode case folding, then groups letters, numbers and underscores into words. Fewer than three words yield `None`.

The `Option<Vec<[u64; 2]>>` holds pairs of fingerprint and exclusive UTF-8 byte end offset in the normalized words joined by single spaces. Compare runs of matching fingerprints and use the offsets to locate passages.

The algorithm considers ASCII letters and digits in groups of 50, retaining the rightmost minimum in a window of 100 hashes. With at least three words but fewer than 149 accepted characters, the result is `Some` with an empty vector.

Text preparation uses Unicode 16.0 for NFKC, case folding and word categories, matching Python 3.14. Use the same Unicode tables for indexing and lookup to keep word boundaries consistent.

Text containing only ASCII and U+00C0 through U+00FF bypasses the general Unicode normalizer. For other text, the Rust build script generates a compact lookup table from the Unicode 16 tables. It uses the leading character of each compatibility decomposition to identify safe normalization boundaries. Sequences that can interact, including combining marks and Hangul Jamo, are normalized together before case folding. Both paths track the same byte offsets and use a fixed circular window.

## Release builds

The [release workflow](.github/workflows/release.yml) builds and tests this package with Rust 1.90.0 on Linux and macOS (x86-64 and ARM64) and Windows (x86-64 MSVC). Pull requests and manual runs produce one archive per target in GitHub Actions.

Every target uses the same generated `Cargo.lock` for a given run. Each archive contains the source tree and lockfile in `source/`, the library and its Rust dependencies in `lib/`, and the compiler details in `rustc.txt`. Prebuilt `.rlib` files require the matching target and Rust toolchain. To rebuild from source, run `cargo build --release --locked --all-features` in `source/`.

Pushing a new tag matching the package version (for example, `v1.2.3` for version `1.2.3`) creates a draft GitHub release with all five archives and `SHA256SUMS` after all builds pass. Review the draft before publishing.

## Performance

Times are medians per call. Time saved is the difference between the reference and Rust times divided by the reference time. Speedup is the reference time divided by the Rust time. Values above 1× favor Rust.

### `hash` vs. Python 3.14 + pHash

| Input | Time vs. reference | Speedup | Rust (µs) | Reference (µs) |
| --- | ---: | ---: | ---: | ---: |
| ASCII 305 B | **84.56% less** | 6.48× | 2.574 | 16.671 |
| Latin 6272 B | **86.25% less** | 7.27× | 51.774 | 376.614 |
| Unicode 7920 B | **91.99% less** | 12.48× | 67.208 | 838.987 |
| Long 34788 B | **92.95% less** | 14.18× | 428.115 | 6,069.658 |

<details>
<summary>hash — latency, throughput, CPU, memory, allocations and I/O</summary>

Each row uses 51 warm Rust calls and 25 reference calls. CPU is mean process time per call. Peak RSS includes the input, libraries and runtime. PSS counts a proportional share of resident pages. VM includes virtual reservations.

| Input | Rust p95 µs | Ref p95 µs | Rust calls/s |
| --- | ---: | ---: | ---: |
| ASCII 305 B | 2.62 | 47.79 | 388,500 |
| Latin 6272 B | 100.8 | 5628.0 | 19,315 |
| Unicode 7920 B | 148.8 | 2515.5 | 14,879 |
| Long 34788 B | 2614.8 | 14,833 | 2335.8 |

| Input | CPU µs | Ref CPU µs | Peak RSS MiB | Ref RSS MiB | End PSS MiB | Peak VM MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| ASCII 305 B | 2.94 | 23.22 | 1.93 | 19.35 | 1.22 | 7.20 |
| Latin 6272 B | 61.63 | 1023.3 | 1.94 | 19.41 | 1.22 | 7.20 |
| Unicode 7920 B | 87.03 | 1112.8 | 2.01 | 19.66 | 1.29 | 7.20 |
| Long 34788 B | 363.1 | 5949.4 | 1.87 | 19.54 | 1.15 | 7.20 |

Each heap column is in bytes. The allocation counts separate new allocations and reallocations. Growth sums requests plus positive resize increments. Output is live heap held by the returned value.

| Input | Input B | First peak | Warm peak | Alloc / realloc | Growth | Output |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| ASCII 305 B | 305 | 64 | 64 | 1 / 0 | 64 | 64 |
| Latin 6272 B | 6,272 | 2,048 | 2,048 | 1 / 5 | 2,048 | 2,048 |
| Unicode 7920 B | 7,920 | 2,048 | 2,048 | 1 / 5 | 2,048 | 2,048 |
| Long 34788 B | 34,788 | 16,384 | 16,384 | 1 / 8 | 16,384 | 16,384 |

The first call includes lazy initialization. The last two columns count minor page faults and involuntary context switches across the CPU batch. The rate uses the supplied input bytes.

| Input | First µs | MiB/s | User µs | System µs | CPU use | Batch calls | Faults | Switches |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| ASCII 305 B | 6.60 | 113.0 | 2.94 | 0 | 100.02% | 8192 | 0 | 0 |
| Latin 6272 B | 60.92 | 115.5 | 61.63 | 0 | 100.01% | 965 | 0 | 0 |
| Unicode 7920 B | 86.60 | 112.4 | 87.03 | 0 | 100.01% | 743 | 0 | 0 |
| Long 34788 B | 571.1 | 77.49 | 363.1 | 0 | 100.01% | 116 | 0 | 0 |

Initial RSS includes the input. Private memory and the mapped stack are end-of-batch values. Retained bytes count live heap after dropping the first result, including any lazy tables.

| Input | Initial RSS MiB | End RSS MiB | Private MiB | Mapped stack KiB | Retained B |
| --- | ---: | ---: | ---: | ---: | ---: |
| ASCII 305 B | 1.86 | 1.94 | 1.17 | 132 | 0 |
| Latin 6272 B | 1.87 | 1.94 | 1.18 | 132 | 0 |
| Unicode 7920 B | 1.81 | 2.01 | 1.24 | 132 | 0 |
| Long 34788 B | 1.77 | 1.87 | 1.11 | 132 | 0 |

Disk traffic, block I/O operations and scheduling counters below cover the full CPU batch. Swap is measured at the end.

| Input | Read B | Write B | Blocks in / out | Major faults | Voluntary switches | Swap KiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| ASCII 305 B | 0 | 0 | 0 / 0 | 0 | 0 | 0 |
| Latin 6272 B | 0 | 0 | 0 / 0 | 0 | 0 | 0 |
| Unicode 7920 B | 0 | 0 | 0 / 0 | 0 | 0 | 0 |
| Long 34788 B | 0 | 0 | 0 / 0 | 0 | 0 | 0 |

</details>

<details>
<summary>Measurement method</summary>

Tests used Rust 1.90.0 in release mode on Linux x86-64 with an Intel Xeon Platinum 8370C. Each process used one logical CPU. Different inputs could run concurrently.

Input sizes count UTF-8 bytes before normalization. The cases cover ASCII, Portuguese, mixed scripts and a longer sequence of numbered entries.

The Rust timer covers the public call on in-memory input after five warm-ups. It excludes startup, input loading, result checks and destruction. The CPU batch includes result destruction. Calls/s is the reciprocal of the median. The p95 column uses nearest rank.

A separate Rust executable measures live heap bytes above the pre-call baseline. Input, stack space and allocator overhead are excluded. All 11 warm allocation checks agreed. Exact agreement applies to the inputs and reference profiles shown.

</details>

## Implementation notes

Rust consumes UTF-8 directly. The reference normalizes and joins the words in Python and passes a memory-backed file to the C++ API. Both count offsets in the normalized byte stream. The rolling hash stores only the upper 32 bits of each key because the lower half is always zero. The window slides one position at a time, so resetting it every 100 groups can change which fingerprints survive.

### Lossless index storage

The lower 32 bits of every emitted key are zero. An index can store the high word and the full 64-bit byte offset in 12 bytes per pair instead of 16. Shift the key back by 32 bits before reading it as a fingerprint.

## Development

Run `cargo test --all-features` with Rust 1.90 or later.

## References

- [pHash reference source](https://github.com/aetilius/pHash/tree/e5bdad184f88c6d0e43f188c634b5e2e10ab7779/src)

## Origin and license

This Rust implementation is licensed under [AGPL-3.0-or-later](https://github.com/3esmit/rust-phash-text/blob/main/LICENSE).

The original [algorithm](src/algorithm.rs) retains its [GPL-3.0-or-later](GPL-3.txt) license and copyright notice.
