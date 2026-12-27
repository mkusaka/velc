#!/bin/bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
r=$(realpath "${VELC_ROOT:-$here/../..}")
if [[ -n ${VELC_ENV:-} ]]; then source "$VELC_ENV"; else source "$r/tools/env.sh"; fi
elf=$(realpath "${VELC_ELF_DIR:-$r/target/velc}")
fp=$(realpath "${VELC_FP_SOURCE:-$r/crates/velc-strtod/src}")
musl=${MUSL_PREFIX:?Set MUSL_PREFIX}
out=$(mktemp -d)
trap 'rm -rf -- "$out"' EXIT
cd "$out"
v=$(dirname "$(realpath "$(command -v verus)")")
flags=(--crate-name velc_strtod --edition 2024 --crate-type lib -Copt-level=3 -Cpanic=abort -Crelocation-model=pic -Ccodegen-units=1 -Cmetadata=velc --emit=obj)
verus --no-cheating --compile "${flags[@]}" "$fp/standalone.rs" -o verified.o
rustc "${flags[@]}" "$fp/standalone.rs" --extern "vstd=$v/libvstd.rlib" -L"dependency=$v" -o normal.o
cmp verified.o normal.o
cp "$elf/strtod.o" archive.o
objs=(verified.o)
if [[ ${VELC_FP_IN_ARCHIVE:-1} == 1 ]]; then cmp archive.o verified.o; objs=(); fi
"$musl/bin/musl-gcc" -O2 -ffreestanding -fno-builtin -fno-pie -Werror -Wall -c "$here/exhaustive.c" -o tester.o
ld -static -z noexecstack -o exhaustive "$elf/crt1.o" tester.o "${objs[@]}" "$elf/libvelc.a"
test -z "$(nm -u exhaustive)"
test -z "$(readelf -lW exhaustive | grep -E 'INTERP|DYNAMIC' || :)"
./exhaustive
echo 'exact binary casts: all 16,777,217 magnitudes, both precisions; signs and rounding modes interleaved'
cp "$fp/"*.rs "$fp/"*.S .
python3 - <<'PY'
from pathlib import Path
p=Path("lib.rs")
s=p.read_text()
needle="c!=46&&c!=69&&c!=101&&c!=88&&c!=120}"
assert s.count(needle)==1
p.write_text(s.replace(needle,"c!=46&&c!=69&&c!=88&&c!=120}"))
PY
if verus --no-cheating --compile "${flags[@]}" standalone.rs -o rejected.o >mutation.log 2>&1; then
   echo 'mutation escaped' >&2; exit 1
fi
test ! -e rejected.o
grep -Fq 'postcondition not satisfied' mutation.log
echo 'rejected decimal exponent-as-terminator mutation'
