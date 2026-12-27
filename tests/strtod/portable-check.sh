#!/usr/bin/env bash
# Use a scratch output directory: generated headers, objects, and records are not source files.
set -euo pipefail
src_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
if [[ -n ${VELC_FP_SOURCE:-} ]]; then source_dir=$(realpath "$VELC_FP_SOURCE")
elif [[ -f $src_dir/standalone.rs ]]; then source_dir=$src_dir
else source_dir=$(realpath "$src_dir/../../crates/velc-strtod/src"); fi
root=$(realpath "${VELC_ROOT:-$src_dir/../..}")
if [[ -n ${VELC_ENV:-} ]]; then source "$VELC_ENV"
else source "$root/tools/env.sh"; fi
v=$(dirname "$(realpath "$(command -v verus)")")
musl=${MUSL_PREFIX:?Set MUSL_PREFIX or use the project env script}
elf=$(realpath "${VELC_ELF_DIR:-$root/target/velc}")
dest=${VELC_TEST_OUT:-$(mktemp -d)}
mkdir -p "$dest";cd "$dest"
export LC_ALL=C
o=(--crate-name velc_strtod --edition 2024 --crate-type lib -Copt-level=3 -Cpanic=abort -Crelocation-model=pic -Ccodegen-units=1 -Cmetadata=velc --emit=obj "$source_dir/standalone.rs")
verus --output-json --compile "${o[@]}" -o fp-musl.o > default-verus.json
rustc "${o[@]}" --extern "vstd=$v/libvstd.rlib" -L"dependency=$v" -o fp-musl-rustc.o
cmp fp-musl{,-rustc}.o
clippy-driver "${o[@]}" --extern "vstd=$v/libvstd.rlib" -L"dependency=$v" -o lint-musl.o -Dwarnings
verus --output-json --compile --cfg velc_fp_exact_ieee "${o[@]}" -o fp-ieee.o > ieee-verus.json
rustc --cfg velc_fp_exact_ieee "${o[@]}" --extern "vstd=$v/libvstd.rlib" -L"dependency=$v" -o fp-ieee-rustc.o
cmp fp-ieee{,-rustc}.o
python3 "$src_dir/abi.py" "$musl/lib/libc.a" fp-musl.o
python3 "$src_dir/edges.py"
"$musl/bin/musl-gcc" -O2 -std=gnu11 -ffreestanding -fno-builtin -Wall -Wextra -Werror -fno-pie \
    -I "$PWD" "-DVELC_INPUT_SEED=${VELC_INPUT_SEED:-274398325}u" -c "$src_dir/differential.c" -o differential.o
"$musl/bin/musl-gcc" -static differential.o -o reference
obj=(fp-musl.o)
if [[ ${VELC_FP_IN_ARCHIVE:-0} == 1 ]]; then
    # Reject an integrated gate that accidentally linked another implementation.
    cp "$elf/strtod.o" archived-strtod.o
    cmp archived-strtod.o fp-musl.o
    obj=()
fi
ld -static -z noexecstack -Map=musl.map -o candidate "$elf/crt1.o" differential.o "${obj[@]}" "$elf/libvelc.a"
ld -static -z noexecstack -Map=ieee.map -o ieee "$elf/crt1.o" differential.o fp-ieee.o "$elf/libvelc.a"
for f in candidate ieee; do
    test -z "$(nm -u "$f")"
    test -z "$(readelf -lW "$f"|grep -E 'INTERP|DYNAMIC' || :)"
done
./reference > ref.bin
./candidate > cand.bin
./ieee > ieee.bin
python3 "$src_dir/oracle.py" ieee.bin
python3 "$src_dir/compare.py"
sha256sum fp-musl.o fp-ieee.o cand.bin ieee.bin
