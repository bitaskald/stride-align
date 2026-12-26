#!/bin/sh

set -eu

script_directory=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
repository_root=$(CDPATH= cd -- "$script_directory/../.." && pwd)
output_directory=${1:-"$repository_root/dist/ruby"}

if ! command -v gem >/dev/null 2>&1; then
  printf '%s\n' "RubyGems is required to build the stride-align gem" >&2
  exit 1
fi

stage_parent=$(mktemp -d "${TMPDIR:-/tmp}/stride-align-ruby-package.XXXXXX")
trap 'rm -rf "$stage_parent"' EXIT HUP INT TERM
stage_package="$stage_parent/stride-align"

cp -R "$script_directory" "$stage_package"
mkdir -p "$stage_package/ext/stride_align/vendor/stride_align"
cp -R "$repository_root/include/stride_align/"* \
  "$stage_package/ext/stride_align/vendor/stride_align/"
mkdir -p "$stage_package/ext/stride_align/vendor"
cp "$repository_root/src/cpp/beider_morse_impl.cpp" \
  "$stage_package/ext/stride_align/vendor/beider_morse_impl.cpp"
mkdir -p "$stage_package/data/bmpm_data"
cp "$repository_root/src/stride_align/bmpm_data/"*.txt \
  "$stage_package/data/bmpm_data/"
mkdir -p "$stage_package/data/matrix_data"
cp "$repository_root/src/stride_align/matrix_data/"* \
  "$stage_package/data/matrix_data/"
ruby "$script_directory/generate-matrix-data.rb" \
  "$repository_root/src/stride_align/matrices/__init__.py" \
  "$stage_package/data/matrix_data"
mkdir -p "$stage_package/data/keyboard_data"
cp "$repository_root/src/stride_align/matrices/keyboard_data/"*.npy \
  "$stage_package/data/keyboard_data/"
cp "$repository_root/LICENSE" "$stage_package/LICENSE"
cp "$repository_root/NOTICE" "$stage_package/NOTICE"

mkdir -p "$output_directory"
output_directory=$(CDPATH= cd -- "$output_directory" && pwd)
(
  cd "$stage_package"
  gem build stride-align.gemspec --output "$output_directory/stride-align-$(ruby -Ilib -rstride_align/version -e 'print StrideAlign::VERSION').gem"
)

printf '%s\n' "$output_directory/stride-align-$(ruby -I"$script_directory/lib" -rstride_align/version -e 'print StrideAlign::VERSION').gem"
