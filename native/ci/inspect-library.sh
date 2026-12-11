#!/usr/bin/env bash
# What a built library needs from the machine that loads it, read from the file (findings 4156, 4157):
#
#   inspect-library.sh <platform> <file.node | file.so | file.whl>...
#
# - linux-*-gnu: the ELF machine is the platform's, no symbol needs a glibc above 2.28 (the
#   manylinux_2_28 floor, Node 20 and later's own).
# - darwin-*: the Mach-O architecture is the platform's and the minimum macOS is at most 11.0.
# - Both: the library unwinds on a panic (ADR-025 clause 15; `version()` says the same where the
#   library can run). Read from std's message "Rust panics must be rethrown", which only the unwinding
#   panic runtime keeps: the fat-LTO link drops it from a library built to abort. Calibrated on
#   1.100.0 (finding 4250): the abort-profile command lines lack it, every binding-profile library has
#   it. An import of `_Unwind_RaiseException` would not do: zig links its unwinder statically.
#
# A wheel is opened and its extension module inspected. Prints one line per library; exit 1 on any
# library outside the claim. Needs objdump and readelf (binutils) on Linux, otool on macOS, python3.
set -euo pipefail
platform=$1
shift
GLIBC_FLOOR=2.28
MACOS_FLOOR=11.0
failed=0
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT

# The newer of two dotted versions.
newer() { printf '%s\n%s\n' "$1" "$2" | sort -V | tail -1; }

inspect() {
  local file=$1 label=$2 problems=()
  local bytes unwinds
  bytes=$(wc -c < "$file" | tr -d ' ')
  if LC_ALL=C grep -aq 'Rust panics must be rethrown' "$file"; then unwinds=yes; else unwinds=no; fi
  [ "$unwinds" = yes ] || problems+=("no unwinding panic runtime (built to abort?)")
  case $platform in
    linux-*-gnu)
      local want machine glibc
      case $platform in
        linux-x64-gnu) want='Advanced Micro Devices X86-64' ;;
        linux-arm64-gnu) want='AArch64' ;;
        *) want='unknown' ;;
      esac
      machine=$(readelf -h "$file" | sed -n 's/^ *Machine: *//p')
      glibc=$(objdump -T "$file" | grep -o 'GLIBC_[0-9][0-9.]*' | sed 's/^GLIBC_//' | sort -uV | tail -1)
      [ "$machine" = "$want" ] || problems+=("machine '$machine', not '$want'")
      [ "$(newer "$glibc" "$GLIBC_FLOOR")" = "$GLIBC_FLOOR" ] || problems+=("needs glibc $glibc, above $GLIBC_FLOOR")
      echo "$label: $bytes bytes, $machine, highest GLIBC_$glibc, unwinds: $unwinds"
      ;;
    darwin-*)
      local want arch minos
      case $platform in
        darwin-arm64) want=arm64 ;;
        darwin-x64) want=x86_64 ;;
        *) want=unknown ;;
      esac
      arch=$(lipo -archs "$file")
      minos=$(otool -l "$file" | awk '/LC_BUILD_VERSION/ {f=1} f && $1 == "minos" {print $2; exit}')
      [ "$arch" = "$want" ] || problems+=("architecture '$arch', not '$want'")
      [ -n "$minos" ] && [ "$(newer "$minos" "$MACOS_FLOOR")" = "$MACOS_FLOOR" ] || problems+=("minimum macOS '$minos', above $MACOS_FLOOR")
      echo "$label: $bytes bytes, $arch, minimum macOS $minos, unwinds: $unwinds"
      ;;
    *) problems+=("platform '$platform' is not claimed") ;;
  esac
  if [ ${#problems[@]} -gt 0 ]; then
    printf '  OUTSIDE THE CLAIM: %s\n' "${problems[@]}"
    failed=1
  fi
}

for file in "$@"; do
  case $file in
    *.whl)
      dir=$scratch/$(basename "$file")
      python3 -c 'import sys, zipfile; zipfile.ZipFile(sys.argv[1]).extractall(sys.argv[2])' "$file" "$dir"
      found=0
      while IFS= read -r so; do inspect "$so" "$(basename "$file") ${so#"$dir"/}"; found=1; done \
        < <(find "$dir" -name '*.so' -o -name '*.dylib')
      [ $found = 1 ] || { echo "$(basename "$file"): no extension module in the wheel"; failed=1; }
      ;;
    *) inspect "$file" "$(basename "$file")" ;;
  esac
done
exit $failed
