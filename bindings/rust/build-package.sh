#!/bin/sh

set -eu

script_directory=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
repository_root=$(CDPATH= cd -- "$script_directory/../.." && pwd)
output_directory=${1:-"$repository_root/dist/rust"}
publish=${2:-}

if ! command -v cargo >/dev/null 2>&1; then
  printf '%s\n' "Cargo is required to build the stride-align crate" >&2
  exit 1
fi
if test -n "$publish" && test "$publish" != "--publish"; then
  printf '%s\n' "usage: $0 [output-directory] [--publish]" >&2
  exit 1
fi

stage_parent=$(mktemp -d "${TMPDIR:-/tmp}/stride-align-rust-package.XXXXXX")
trap 'rm -rf "$stage_parent"' EXIT HUP INT TERM
stage_package="$stage_parent/stride-align"

mkdir -p "$stage_package"
cp "$script_directory/Cargo.toml" "$stage_package/Cargo.toml"
cp "$script_directory/build.rs" "$stage_package/build.rs"
cp "$script_directory/README.md" "$stage_package/README.md"
cp -R "$script_directory/src" "$stage_package/src"
cp -R "$script_directory/native" "$stage_package/native"
cp -R "$script_directory/tests" "$stage_package/tests"

mkdir -p "$stage_package/vendor/include"
cp -R "$repository_root/include/stride_align" "$stage_package/vendor/include/stride_align"
mkdir -p "$stage_package/vendor/go"
for source in bridge.cpp bridge.h embedded_data.hpp target_profile.hpp; do
  cp "$repository_root/bindings/go/$source" "$stage_package/vendor/go/$source"
done
cp "$repository_root/src/cpp/beider_morse_impl.cpp" \
  "$stage_package/vendor/beider_morse_impl.cpp"
cp "$repository_root/LICENSE" "$stage_package/LICENSE"
cp "$repository_root/NOTICE" "$stage_package/NOTICE"

cargo package \
  --manifest-path "$stage_package/Cargo.toml" \
  --target-dir "$stage_parent/package-target" \
  --allow-dirty

version=$(awk -F '"' '/^version = / { print $2; exit }' "$stage_package/Cargo.toml")
artifact="$stage_parent/package-target/package/stride-align-$version.crate"
if test ! -f "$artifact"; then
  printf '%s\n' "Cargo did not produce $artifact" >&2
  exit 1
fi

contents="$stage_parent/package-contents.txt"
tar -tzf "$artifact" > "$contents"
if grep -E '/(\.agents|\.claude|\.codex|\.git|\.github|\.idea|\.vscode|__pycache__|\.pytest_cache|\.ruff_cache|\.mypy_cache|\.venv)(/|$)|/(\.env|\.DS_Store)$|\.(o|so|dylib|dll|pyc|pyo|swp|swo)$|/target/' "$contents"; then
  printf '%s\n' "the Rust package contains forbidden workspace or build state" >&2
  exit 1
fi
for required in \
  "stride-align-$version/LICENSE" \
  "stride-align-$version/NOTICE" \
  "stride-align-$version/vendor/include/stride_align/core.hpp" \
  "stride-align-$version/vendor/go/bridge.cpp" \
  "stride-align-$version/vendor/go/embedded_data.hpp" \
  "stride-align-$version/vendor/beider_morse_impl.cpp"; do
  if ! grep -Fx "$required" "$contents" >/dev/null; then
    printf '%s\n' "the Rust package is missing $required" >&2
    exit 1
  fi
done

unpacked="$stage_parent/unpacked"
mkdir -p "$unpacked"
tar -xzf "$artifact" -C "$unpacked"
(
  cd "$unpacked/stride-align-$version"
  STRIDE_ALIGN_RUST_BACKEND=generic cargo test --quiet
)

mkdir -p "$output_directory"
output_directory=$(CDPATH= cd -- "$output_directory" && pwd)
cp "$artifact" "$output_directory/"
final_artifact="$output_directory/stride-align-$version.crate"

if test "$publish" = "--publish"; then
  cargo publish --manifest-path "$stage_package/Cargo.toml" --allow-dirty
fi

if command -v shasum >/dev/null 2>&1; then
  shasum -a 256 "$final_artifact"
else
  sha256sum "$final_artifact"
fi
printf '%s\n' "$final_artifact"
