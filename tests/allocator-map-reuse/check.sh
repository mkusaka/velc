#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
export VELC_OUT=$(realpath "$1")
out=$(mktemp -d); trap 'rm -rf "$out"' EXIT
sdk="$root/tools/velc-cc"
# Read the exact archive member actually linked, not the profile's directory.
# The release's rustc/Verus twin is independently checked when available.
ar p "$VELC_OUT/libvelc.a" allocator.o >"$out/linked-allocator.o"
if [[ -e "$VELC_OUT/allocator.o" ]]; then cmp "$out/linked-allocator.o" "$VELC_OUT/allocator.o"; fi
if [[ -e "$VELC_OUT/allocator-rustc.o" ]]; then cmp "$out/linked-allocator.o" "$VELC_OUT/allocator-rustc.o"; fi
nm -S --defined-only "$out/linked-allocator.o" >"$out/allocator.nm"
grep -Eq ' [Tt] __velc_malloc$' "$out/allocator.nm"
if grep -Eq ' 0*18 b _R[^ ]*allocator8RECYCLED$' "$out/allocator.nm"; then
    grep -Eq ' d _R[^ ]*pool7CLASSES$' "$out/allocator.nm"
    policy=pool
else
    if grep -Eq '(allocator8RECYCLED|pool7CLASSES)$' "$out/allocator.nm"; then
        echo 'ambiguous compiled allocator policy' >&2; exit 1
    fi
    policy=direct
fi
required=${2:-auto}
case "$required" in auto|pool|direct) ;; *) exit 64;; esac
if [[ $required != auto && $policy != "$required" ]]; then
    echo "declared allocator policy $required disagrees with linked member $policy" >&2
    exit 65
fi
bash "$sdk" --velc-dynamic -std=c11 -O2 -Wall -Wextra -Werror -c "$root/tests/allocator-map-reuse/fixture.c" -o "$out/pair.o"
bash "$sdk" "$out/pair.o" -Wl,-Map="$out/map" -o "$out/static"
bash "$sdk" --velc-dynamic "$out/pair.o" -o "$out/dynamic"
grep -Fq 'libvelc.a(allocator.o)' "$out/map"
test -z "$(nm -u "$out/static")"
readelf -lW "$out/dynamic" | grep -F "Requesting program interpreter: $VELC_OUT/libc.so]" >/dev/null
for p in static dynamic;do timeout 15 env -i LC_ALL=C "$out/$p" "$policy";done
echo "PASS native exact map cache ($policy): mapping policy, zeroing, alignment, realloc, ENOMEM, fork and concurrent live addresses"
