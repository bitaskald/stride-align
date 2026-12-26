# stride-align for Rust

The `stride-align` crate exposes the complete exported R capability set through
Rust-native enums, structs, slices, `Option`, and `Result`. It uses the shared
C++20 implementation for scalar scoring, one-to-many batches, global and
per-query top-k, dense and sparse cdist, tracebacks, substitution and keyboard
matrices, phonetics, and dynamic time warping.

The crate version is `0.6.1`, matching the current Python patch release.

## Install

After the crate is published to crates.io:

```sh
cargo add stride-align@0.6.1
```

Until then, use the checkout directly:

```toml
[dependencies]
stride-align = { git = "https://github.com/bitaskald/stride-align", package = "stride-align" }
```

Rust 1.74 or newer and a C++20 compiler are required. The source package
currently supports Linux and macOS on x86-64, AArch64, LoongArch64, POWER64,
and RISC-V 64 where the corresponding compiler target flags are available.
The platforms actually validated for the initial package are recorded in the
[new-language checklist](../../docs/adding-a-new-language.md); compiler recipes
alone are not presented as hardware validation.

The exact 0.6.1 archive was also built and tested on the project's Linux/x86-64
host; see the
[`naamah` validation record](https://github.com/bitaskald/stride-align/blob/main/bindings/rust/validation/naamah-linux-x86_64-0.6.1.md).

## First comparison

```rust
use stride_align::{levenshtein_normalized_score, Result};

fn main() -> Result<()> {
    let score = levenshtein_normalized_score("naïve", "naive")?;
    println!("{score:.3}");
    Ok(())
}
```

Rust `str` values cross the native boundary as length-delimited UTF-8, so
Unicode and embedded NUL are preserved. Public indices are zero-based. APIs
that can have no result use `Option`; native failures and validation errors use
`stride_align::Error`.

Rust string inputs are non-null `&str`; the crate does not assign a score to a
missing-string sentinel. Keep nullable source data as `Option<&str>` and
propagate `None` before calling a scorer. Plural scorer functions are explicitly
one query to many targets and return an empty vector for an empty target slice;
Rust callers use `zip` when they want elementwise pairs rather than R-style
length-one broadcasting.

## Batch, cdist, and top-k

```rust
use stride_align::{
    cdist, cdist_top_k, cdist_top_k_per_query, levenshtein_scores,
    levenshtein_top_k, Result, Scorer,
};

fn main() -> Result<()> {
    let targets = ["kitten", "sitting", "bitten", "mittens"];
    let values = levenshtein_scores("kitten", &targets)?;
    let nearest = levenshtein_top_k("kitten", &targets, 2)?;

    let queries = ["cat", "dog"];
    let dictionary = ["cat", "cot", "dog"];
    let dense = cdist(&queries, &dictionary, Scorer::Jaro, None)?;

    // At most two cells across the whole grid.
    let global = cdist_top_k(
        &queries, &dictionary, Scorer::Jaro, 2, false, None,
    )?;

    // Up to two targets independently for every query.
    let grouped = cdist_top_k_per_query(
        &queries,
        &dictionary,
        Scorer::LevenshteinNormalized,
        2,
        None,
    )?;

    println!("{} {} {} {} {}", values.len(), nearest.len(), dense.len(), global.len(), grouped.len());
    Ok(())
}
```

Slice operations flatten their strings once and enter C++ once. Distance
scorers rank smaller values first; similarities rank larger values first.
Threshold and native cdist top-k operations require normalized/similarity
scorers because their pruning bounds use that scale.

Substitution-matrix selection accepts raw alignment scores. Its top-k methods
retain only the best candidates while scoring, and its threshold method emits
only qualifying pairs. These methods avoid building a dense score grid and
copy query/target strings only for returned matches. Ties keep source index
order. A request for zero matches skips alignment work.

Levenshtein and Indel `*_cutoff` methods pass the limit into native scoring.
Distance methods return at most `cutoff + 1`; normalized methods take a
similarity floor in `[0, 1]` and return zero below it.

## Alignment, matrices, phonetics, and DTW

```rust
use stride_align::{
    blosum62, dtw, smith_waterman_path, soundex_all, Result,
};

fn main() -> Result<()> {
    let alignment = smith_waterman_path("ACCGT", "CCG", None)?;
    println!("{} {}", alignment.path.score, alignment.path.cigar);

    let protein = blosum62()?;
    println!("{}", protein.smith_waterman_score("HE", "HH", None)?);

    println!("{:?}", soundex_all(&["Robert", "Rupert", "Rubin"])?);
    println!("{}", dtw(&[1.0, 2.0, 3.0], &[2.0, 2.0, 4.0], None)?);
    Ok(())
}
```

The package includes the full BLOSUM/PAM catalog, nucleotide and ASCII
matrices, the QWERTY keyboard matrix, custom/NCBI-text matrix construction,
keyboard confusion-count and NumPy loaders, all R phonetic encoders, linear
and affine alignment paths, CIGAR helpers, LCS, n-gram similarities, fuzzy
token ratios, Ratcliff-Obershelp, and Monge-Elkan.

## Import-based CPU dispatch

Cargo builds `_generic` plus one shared library for every ISA profile accepted
by the target compiler. These libraries are embedded as independent byte
images in the Rust artifact; they are not linked into the Rust executable.

On first native call, the crate:

1. writes and loads only the portable generic library;
2. asks its baseline CPU detector for the ordered intersection of packaged and
   CPU/OS-compatible backends;
3. writes and dynamically imports the first usable optimized library;
4. retains generic as the unconditional fallback.

On x86-64 the preference order is AVX-512 BW/VL, AVX2, SSE4.1, then generic.
The AVX2 profile requires the complete x86-64-v3 feature set and AVX-512 uses
the x86-64-v4 set. Other builds can select NEON, 128-bit SVE/SVE2, LSX/LASX,
VSX, or RVV. Optimized instructions are neither linked into the detector nor
mapped before the compatibility check.

Inspect or force dispatch before the first native call:

```rust
println!("{}", stride_align::backend()?);
println!("{:?}", stride_align::stride_available_backends()?);
```

```sh
STRIDE_ALIGN_RUST_BACKEND=generic cargo test --manifest-path bindings/rust/Cargo.toml
STRIDE_ALIGN_RUST_BACKEND=avx2 cargo test --manifest-path bindings/rust/Cargo.toml
```

An unknown, unpackaged, or CPU-incompatible override returns an error before
scoring. Loading requires a writable process temporary directory and permission
to dynamically load the extracted library. The private file and directory are
unlinked immediately after loading. Sandboxed or hardened deployments that
prohibit extraction or dynamic loading are not currently supported.

## Build, audit, and package

From a checkout:

```sh
cargo fmt --manifest-path bindings/rust/Cargo.toml -- --check
cargo clippy --manifest-path bindings/rust/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path bindings/rust/Cargo.toml
python3 bindings/rust/check-r-api-parity.py
bindings/rust/build-package.sh
```

The package script stages the shared headers and generated native resources,
builds `dist/rust/stride-align-0.6.1.crate`, inspects every archive entry for
workspace/build state, and tests the exact archive with generic dispatch from
outside the repository.

For crates.io, store the token with `cargo login` (Cargo writes its standard
per-user credentials file) or set `CARGO_REGISTRY_TOKEN` in the publishing
environment. Never add the token to this repository. After the dry run and
artifact checks pass, publish the same staged source with:

```sh
bindings/rust/build-package.sh dist/rust --publish
```
