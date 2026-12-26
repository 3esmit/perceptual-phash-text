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

Text preparation uses Unicode 16.0 for NFKC, case folding and word categories, matching Python 3.14. Changing Unicode versions may change word boundaries and previously stored fingerprints.

Text containing only ASCII and U+00C0 through U+00FF bypasses the general Unicode normalizer. For other text, the Rust build script generates a compact lookup table from the pinned Unicode crates. It uses the leading character of each compatibility decomposition to identify safe normalization boundaries. Sequences that can interact, including combining marks and Hangul Jamo, are normalized together before case folding. Both paths track the same byte offsets and use a fixed circular window.

## Implementation notes

The Rust API consumes UTF-8 directly. The reference comparison first normalizes and joins words in Python and feeds a memory-backed file to the C++ API. Both count offsets in that normalized byte stream. The rolling hash stores only the upper 32 bits of each key because the lower half is always zero. The older 0.9.4 and 0.9.6 implementations reset the window every 100 groups and count positions from after the first 50 bytes.

### Lossless index storage

The lower 32 bits of every emitted key are zero. An index can store the high word and the full 64-bit byte offset in 12 bytes per pair instead of 16. Shift the key back by 32 bits before reading it as a fingerprint. Round-trip checks recovered every tested value. This is an optional storage format. The public API and hashing cost are unchanged.

## Performance and resource use

The v7 run checked all 4 cases below against freshly executed references and the v6 outputs. The v6 column gives the earlier Rust median for the same input. The two runs were independent, so changes between releases also reflect machine load.

Tests used Rust 1.90.0 in release mode on Linux x86-64 with an Intel Xeon Platinum 8370C. Each process ran on one logical CPU. Different cases could run concurrently. Times are per call. Input sizes count UTF-8 bytes before normalization. The cases cover ASCII, Portuguese, mixed scripts and a longer sequence of numbered entries.

CPU is mean process time per call. Peak RSS includes the input, libraries and runtime. PSS counts a proportional share of resident pages. VM includes virtual reservations. Rust used one thread.

### `hash` and Python 3.14 + pHash e5bdad184

All 4 outputs matched. Rust had a lower median in 4 of 4 cases. Each row uses 51 warm Rust calls and 25 reference calls. A ratio above 1 favors Rust.

| Input | v6 µs | v7 µs | v7 p95 µs | Ref µs | Ref p95 µs | Ref / Rust | Calls/s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| ASCII 305 B | 1.07 | 2.57 | 2.62 | 16.67 | 47.79 | 6.477× | 388,500 |
| Latin 6272 B | 25.48 | 51.77 | 100.8 | 376.6 | 5628.0 | 7.274× | 19,315 |
| Unicode 7920 B | 29.25 | 67.21 | 148.8 | 839.0 | 2515.5 | 12.483× | 14,879 |
| Long 34788 B | 160.5 | 428.1 | 2614.8 | 6069.7 | 14,833 | 14.178× | 2335.8 |

| Input | CPU µs | Ref CPU µs | Peak RSS MiB | Ref RSS MiB | End PSS MiB | Peak VM MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| ASCII 305 B | 2.94 | 23.22 | 1.93 | 19.35 | 1.22 | 7.20 |
| Latin 6272 B | 61.63 | 1023.3 | 1.94 | 19.41 | 1.22 | 7.20 |
| Unicode 7920 B | 87.03 | 1112.8 | 2.01 | 19.66 | 1.29 | 7.20 |
| Long 34788 B | 363.1 | 5949.4 | 1.87 | 19.54 | 1.15 | 7.20 |

<details>
<summary>Rust allocations, throughput and operating system counters</summary>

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

The Rust timer covers the public call on in-memory input after five warm-ups. It excludes startup, input loading, result checks and destruction. First call reports one cold measurement. A separate CPU batch includes result destruction. Calls/s is the reciprocal of the median. The p95 column uses nearest rank.

A separate Rust executable records live heap bytes above the pre-call baseline. The input, stack space and allocator overhead are excluded. All 11 warm allocation checks agreed. Exact agreement applies to the cases and reference versions shown.

</details>

<details>
<summary>Other implementations in the earlier benchmark</summary>

The following timings come from the previous comparison on its standard input. They are kept separate because the measurement sessions and some output formats differ.

| Earlier input | Implementation | Median µs | p95 µs | Output or scope |
| --- | --- | ---: | ---: | ---: |
| 6,272 B, normalized file | pHash 0.9.4 (C++) | 34.40 | 35.23 | 41 vs 82 pairs |
| 6,272 B, normalized file | pHash 0.9.6 (C++) | 35.30 | 57.63 | 41 vs 82 pairs |

</details>

## Development

Run `cargo test --all-features` with Rust 1.90 or later.

## References

- <https://github.com/aetilius/pHash/tree/e5bdad184f88c6d0e43f188c634b5e2e10ab7779/src>

## Origin and license

Original Rust implementation at revision `cf2593cf24a7f5633393ce2afda87690086749eb`. See [AGPL-3.0-or-later](https://github.com/3esmit/perceptual-phash-text/blob/0bc5835e7216a17756f125fd0236c867b8de05bf/LICENSE).

The original [algorithm](src/algorithm.rs) retains its [GPL-3.0-or-later](GPL-3.txt) license and copyright notice.
