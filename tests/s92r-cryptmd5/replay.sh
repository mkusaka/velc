#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
ref=${1:?exact pinned musl prefix}
digest=c9fec8b16716f16a11c2e757edbc0cfd1ee5bbd132141f68d2f960781662627d
printf '%s  %s\n' "$digest" "$ref/lib/libc.a" | sha256sum -c -
scratch=$(mktemp -d); trap 'rm -rf -- "$scratch"' EXIT
p=crates/velc-cryptmd5/src/standalone.rs
opts=(--crate-name velc_cryptmd5 --crate-type lib --edition 2024 -Cpanic=abort
      -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -D warnings)
deps=(--extern "vstd=$VERUS_DIR/libvstd.rlib" -L "dependency=$VERUS_DIR")
rustfmt --edition 2024 --check "$p"
clippy-driver "${opts[@]}" "${deps[@]}" "$p" -o "$scratch/clippy.o"
rustc "${opts[@]}" "${deps[@]}" "$p" -o "$scratch/ordinary.o"
verus --no-cheating --output-json --compile "${opts[@]}" "$p" -o "$scratch/verified.o" >"$scratch/verification.json"
cmp "$scratch/ordinary.o" "$scratch/verified.o"
readelf -sW "$scratch/verified.o" | grep -Eq 'FUNC[[:space:]]+GLOBAL[[:space:]]+DEFAULT.* __crypt_md5$'
cmp <(nm -u "$scratch/verified.o" | awk '{print $NF}'|LC_ALL=C sort) <(printf 'bcmp\nmemcpy\nmemset\n')
cc="$ref/bin/musl-gcc"
"$cc" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fno-pie -c tests/s92r-cryptmd5/cases.c -o "$scratch/cases.o"
"$cc" -static -no-pie -Wl,-Map,"$scratch/reference.map" "$scratch/cases.o" -o "$scratch/reference"
"$cc" -static -no-pie -Wl,-Map,"$scratch/candidate.map" "$scratch/cases.o" "$scratch/verified.o" -o "$scratch/candidate"
grep -Fq 'libc.a(crypt_md5.lo)' "$scratch/reference.map"
if grep -Fq 'libc.a(crypt_md5.lo)' "$scratch/candidate.map"; then exit 1; fi
for mode in reference candidate; do
    timeout 15 "$scratch/$mode" >"$scratch/$mode.out" 2>"$scratch/$mode.err"
    test ! -s "$scratch/$mode.err"
    test "$(wc -l <"$scratch/$mode.out")" -eq 1563
done
cmp "$scratch/reference.out" "$scratch/candidate.out"
printf 'b4cf8a9b419a37a5cd1f7e8c50ed77560d2ab9a8f95e14d98ea36144e9fea16b  %s\n' "$scratch/candidate.out" | sha256sum -c -
echo "PASS private legacy __crypt_md5: 1563 exact synthetic observations with pinned static ancillary"
