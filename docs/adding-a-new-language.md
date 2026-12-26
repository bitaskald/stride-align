# Adding a new language binding

A language target is complete only when its implementation, package, tests,
documentation, release artifacts, and published discovery paths are complete.
Copy this checklist into the tracking issue or pull request and keep links to
the resulting files and release evidence beside the checked items.

Database extensions may replace package-registry steps with their download
repository and server compatibility matrix, but they do not skip the build,
test, documentation, or publication phases.

## 1. Define the contract

- [ ] Add the public interface to
  [`bindings/targets.toml`](https://github.com/bitaskald/stride-align/blob/main/bindings/targets.toml).
  The documentation tests derive their expected homepage and API panels from
  this inventory, so a target cannot be registered without those surfaces.
- [ ] Name the reference surface and record deliberate exclusions. Native
  language bindings normally follow the exported R surface; Python-only
  compatibility packages are separate migration aids.
- [ ] Map names, scalar and collection types, missing values, result records,
  matrix shapes, index bases, callbacks, and errors into host-language
  conventions.
- [ ] Decide the minimum runtime version, supported operating systems and
  architectures, compiler baseline, and source-versus-binary distribution.
- [ ] Decide whether versions move in lockstep with Python and document any
  language-only patch-release exception.

## 2. Add the source target

- [ ] Create `bindings/<language>/` with the adapter, build configuration,
  package metadata, version source, tests, build script, and package README.
- [ ] Reuse the shared C++ headers and generated resource catalogs instead of
  copying algorithms into the adapter.
- [ ] Bundle every runtime resource the installed package needs: matrix data,
  keyboard data, Beider-Morse rules, licenses, and notices.
- [ ] Wire the target into top-level build options and contributor commands so
  a clean checkout can discover and build it without private shell state.
- [ ] Add only native build products to `.gitignore`; verify that binding
  source directories are not hidden by broad ignore rules such as `lib/`.

## 3. Implement dispatch and the public API

- [ ] Keep CPU detection in a portable baseline module. An unsupported ISA
  must never be linked into or executed by the detector.
- [ ] Build each SIMD backend as a separately loadable module and let the host
  language load the best CPU-compatible module, matching Python's import-based
  dispatch design.
- [ ] Provide an environment override for backend testing, reject unknown or
  CPU-incompatible overrides, and expose the active and available backends.
- [ ] Cover the reference surface: scalar and vectorized pair scoring,
  one-to-many selection, global and per-query top-k, dense `cdist`, alignment
  score and traceback objects, substitution and keyboard matrices, phonetics,
  and DTW.
- [ ] Preserve Unicode without lossy transcoding. Define broadcasting,
  missing-value, empty-input, and embedded-NUL behavior explicitly.
- [ ] Add a machine-checked parity audit so a future reference-language export
  cannot silently disappear from the new binding.

## 4. Package from a clean tree

- [ ] Fill in package name, version, summary, license, authors, source,
  documentation, issue tracker, and minimum runtime metadata.
- [ ] Build into a language-specific directory under `dist/` and make the
  script print the exact artifact path.
- [ ] Inspect the source archive file-by-file. It must contain required C++
  headers, generated data, licenses, and notices, and exclude credentials,
  editor state, `.agents/`, `.claude/`, `.codex/`, caches, logs, object files,
  and unrelated release artifacts.
- [ ] Install the exact artifact into a fresh temporary package home and run a
  smoke test from outside the repository so checkout files cannot mask missing
  package contents.
- [ ] For hosted binaries, generate the repository manifest, SHA-256 ledger,
  English and Chinese download indexes, and installer metadata from the same
  artifact set.
- [ ] Confirm that uninstalling or changing the package home does not require
  Python, R, another binding framework, or repository-relative data at runtime.

## 5. Test every supported path

- [ ] Run scalar, equal-length vector, length-one broadcast, one-to-many,
  selection, `cdist`, alignment, matrix, phonetic, DTW, Unicode, missing-value,
  empty-input, and error-contract tests.
- [ ] Force the generic backend and every backend available on the test host;
  also test an invalid override and the automatic selection path.
- [ ] Run the parity audit against the reference API and keep the audit in the
  normal test suite.
- [ ] Add the language/runtime and platform matrix to continuous integration,
  including artifact build, isolated install, generic dispatch, and optimized
  dispatch jobs. Keep registry publication gated separately from pull-request
  tests.
- [ ] Build and test on real hardware for every claimed binary target. Record
  the host, OS, architecture, runtime/compiler versions, backend selected, and
  artifact checksum.
- [ ] For source-only targets, test at least one clean install on each claimed
  OS/architecture family and record unverified families as such.
- [ ] Measure scalar call overhead and at least one batch workload so the
  adapter does not accidentally cross the native boundary once per target.

## 6. Document and make the target discoverable

- [ ] Write `bindings/<language>/README.md` with registry and local install
  commands, build prerequisites, dispatch behavior and override, a quick start,
  data/index conventions, complete capability summary, exclusions, and tests.
- [ ] Add the language to the English and Simplified Chinese root READMEs and
  their documentation tables.
- [ ] Add it to both API landing-page introductions, type/index tables, and
  every generated cross-language example in `tools/api_catalog.py`.
- [ ] Add install, first-score, corpus-search, and spell-checker panels to the
  English and Chinese homepages; update `website/language-switch.js` and the
  homepage completeness tests at the same time.
- [ ] Document native-boundary and dispatch details in `docs/cpp-core.md`.
- [ ] Add the package guide and this checklist to `llms.txt`; regenerate
  `llms-full.txt` so the new examples are present in the full context bundle.
- [ ] Add a changelog entry and update package/site metadata that enumerates
  supported interfaces.
- [ ] Run `tools/md_to_html.py`, inspect the generated binding and API pages,
  and run the documentation tests and local-link checker.

## 7. Release and verify

- [ ] Store registry credentials in that registry's standard per-user
  credentials file or environment, never in the repository or an artifact.
- [ ] Build the release from the intended commit and a clean working tree.
  Record the commit, package version, artifact name, size, and SHA-256 digest.
- [ ] Publish to the language registry or project download repository. Do not
  overwrite an existing immutable version; make a patch release if an artifact
  is wrong.
- [ ] If publication is automated, add only the narrowly scoped registry
  secret and protected release trigger required by that registry; test the
  build path without exposing or echoing the secret.
- [ ] Verify the registry's authoritative API, then install by name and version
  into a new package home and run the public smoke test plus backend report.
- [ ] Tag the exact source commit used for the artifacts and verify that a
  checkout of the tag rebuilds the same source contents.
- [ ] Deploy the generated website and verify the homepage selector, binding
  guide, API examples, `llms.txt`, and `llms-full.txt` over HTTPS.
- [ ] Record unsupported platforms, deferred binary targets, and follow-up work
  in the release notes rather than implying broader validation.

## Ruby 0.6.0 completion record

| Area | Status | Evidence |
| --- | --- | --- |
| Contract | Complete | Ruby mirrors the exported R surface; Python compatibility packages remain Python-only. |
| Source and package | Complete | [`bindings/ruby/`](../bindings/ruby/) and [`stride-align.gemspec`](https://github.com/bitaskald/stride-align/blob/main/bindings/ruby/stride-align.gemspec) |
| Import dispatch | Complete | [`lib/stride_align.rb`](https://github.com/bitaskald/stride-align/blob/main/bindings/ruby/lib/stride_align.rb) loads `_generic` before a compatible ISA extension. |
| API parity | Complete | [`test_stride_align.rb`](https://github.com/bitaskald/stride-align/blob/main/bindings/ruby/test/test_stride_align.rb) audits the R `NAMESPACE`. |
| Package documentation | Complete | [`bindings/ruby/README.md`](../bindings/ruby/README.md) |
| Target inventory | Complete | [`bindings/targets.toml`](https://github.com/bitaskald/stride-align/blob/main/bindings/targets.toml) drives documentation coverage tests. |
| Public documentation source | Complete | Root READMEs, bilingual homepages, generated API examples, C++ core notes, changelog, and LLM indexes include Ruby. |
| macOS arm64 validation | Complete | A fresh 0.6.0 gem install selected NEON and passed 107 assertions under Ruby 2.6. |
| Linux x86-64 validation | Complete | The 0.6.0 source gem was built and installed on `naamah`. |
| Other architectures | Unverified | The source build contains backend recipes, but no additional Ruby package installs are recorded yet. |
| Registry release | Complete | [`stride-align` 0.6.0 on RubyGems](https://rubygems.org/gems/stride-align/versions/0.6.0) |
| Artifact identity | Complete | The RubyGems download and `dist/ruby/stride-align-0.6.0.gem` are byte-identical: SHA-256 `f9ad76184c0da92eb1b03091ed3666da8632533b454614e6e87c13bf988d727d`. |
| Continuous integration | Pending | Add isolated Ruby package builds and generic/optimized dispatch tests to CI. |
| Performance validation | Pending | Record scalar-call overhead and a native batch workload for the Ruby adapter. |
| Tagged release source | Pending | Ruby source has not yet landed in a tagged commit that identifies the source used for the published gem. |
| Website publication | Pending | Publish and verify the generated site after these documentation changes land. |

Change pending rows to `Complete` only after attaching the CI run, benchmark,
tag, or deployed URL that proves the step. Publication status is intentionally
not inferred from source changes alone.

## Rust 0.6.1 completion record

| Area | Status | Evidence |
| --- | --- | --- |
| Contract | Complete | Rust mirrors all 224 exported R names; Python compatibility packages remain Python-only. `Vec`, `Option`, `Result`, typed records, zero-based indices, and source distribution are documented in the crate guide. |
| Source and package | Complete | [`bindings/rust/`](../bindings/rust/) and the top-level Cargo workspace contain the adapter, native bridge, build recipe, tests, and package metadata. |
| Import dispatch | Complete | Cargo embeds separately compiled native libraries; [`ffi.rs`](https://github.com/bitaskald/stride-align/blob/main/bindings/rust/src/ffi.rs) loads generic detection before a compatible ISA backend. |
| API parity | Complete | [`check-r-api-parity.py`](https://github.com/bitaskald/stride-align/blob/main/bindings/rust/check-r-api-parity.py) audits all exports in the R `NAMESPACE`. |
| Package documentation | Complete | [`bindings/rust/README.md`](../bindings/rust/README.md) |
| Target inventory | Complete | [`bindings/targets.toml`](https://github.com/bitaskald/stride-align/blob/main/bindings/targets.toml) drives documentation coverage tests. |
| Public documentation source | Complete | Root READMEs, bilingual homepages, generated API examples, C++ core notes, changelog, and LLM indexes include Rust. |
| macOS arm64 validation | Complete | Local tests under Rust 1.97.1 selected NEON; generic, invalid-override, API, Clippy, and package tests passed. |
| Linux x86-64 validation | Complete | The [real-host validation record](../bindings/rust/validation/naamah-linux-x86_64-0.6.1.md) captures Ubuntu 26.04, Threadripper PRO 5995WX, GCC 16.1, Rust/Cargo 1.74, automatic AVX2 selection, forced generic/AVX2 tests, and artifact identity. |
| Other architectures | Unverified | The source build contains backend recipes, but no Rust installs on AArch64 Linux, LoongArch, POWER, or RISC-V are recorded yet. |
| Source artifact | Complete | `dist/rust/stride-align-0.6.1.crate` is 203,254 bytes with SHA-256 `ff9bff2629d15436b76613d91e20e4d79adc69d51c2fa06b3c4621ba2d72363c`; its 56 entries were audited and the extracted package passed forced-generic tests outside the checkout. |
| Continuous integration | Configured | [`.github/workflows/rust.yml`](https://github.com/bitaskald/stride-align/blob/main/.github/workflows/rust.yml) covers stable Linux/macOS, Rust 1.74, generic dispatch, parity, formatting, Clippy, and the exact package; mark complete after a hosted run passes. |
| Registry release | Pending | Publish 0.6.1 to crates.io only from the audited source artifact, then install and verify it by registry name. |
| Performance validation | Complete | The [`naamah` record](../bindings/rust/validation/naamah-linux-x86_64-0.6.1.md) reports a release-mode 500,000-call scalar sample and a one-to-4,096 batch workload under AVX2, including flattening and result allocation. |
| Tagged release source | Pending | Tag the exact commit used after publication. |
| Website publication | Pending | Publish and verify the generated site after these documentation changes land. |

As with Ruby, a source recipe is not evidence that a CPU/OS family has been
tested. Keep unverified rows explicit until a real-host package install exists.
