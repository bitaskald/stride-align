# Rust 0.6.1 validation on `naamah`

Validated 2026-08-15 from the exact source archive, outside the stride-align
checkout.

| Field | Value |
| --- | --- |
| Host | `naamah` |
| OS | Ubuntu 26.04 LTS, Linux 7.0.0-29-generic |
| Architecture | `x86_64` |
| CPU | AMD Ryzen Threadripper PRO 5995WX 64-Cores |
| C++ compiler | GCC 16.1.0 |
| Rust | `rustc 1.74.0 (79e9716c9 2023-11-13)` |
| Cargo | `cargo 1.74.0 (ecb9851af 2023-10-18)` |
| Artifact | `stride-align-0.6.1.crate`, 203,254 bytes |
| SHA-256 | `ff9bff2629d15436b76613d91e20e4d79adc69d51c2fa06b3c4621ba2d72363c` |

The source build packaged `sse41`, `avx2`, `avx512bwvl`, and `generic` native
libraries. The portable detector reported the CPU-compatible set as `avx2`,
`sse41`, and `generic`; automatic dispatch selected `avx2`. AVX-512 remained
packaged but was not loaded on this CPU.

The complete crate test suite passed with automatic dispatch. The four API
tests then passed again with `STRIDE_ALIGN_RUST_BACKEND=generic` and with
`STRIDE_ALIGN_RUST_BACKEND=avx2`. The invalid-override test also passed. After
the initial native compilation, both forced-backend test runs reused the same
build and completed without recompilation. The lifecycle assertion confirmed
that extracted native files were unlinked after loading.

## Release-mode adapter workload

An optimized Rust consumer was linked against `cargo build --release` output
and run with automatic AVX2 dispatch. After warm-up, five samples measured:

| Workload | Sample size | Median |
| --- | --- | --- |
| Scalar normalized Levenshtein, 24-byte strings | 500,000 calls per sample | 119.7 ns/call |
| One-to-4,096 normalized Levenshtein batch | 200 calls (819,200 pairs) per sample | 159.3 ns/pair; 6,278,669 pairs/s |

The batch number includes Rust-side string flattening and result allocation.
It uses one native call per 4,096-target collection, as verified by the batch
facade and stable C ABI rather than one FFI transition per target. These are a
host-specific adapter check, not a cross-platform performance claim.
