#!/usr/bin/env bash
set -euo pipefail
D=$(cd "$(dirname "$0")" && pwd)
B=$(realpath "${1:?S32 velc source directory at c24cb80}")
A=$(realpath "${2:?owned velc runtime archive and crt1 directory}")
source "$B/tools/env.sh"
T=$(mktemp -d); trap 'rm -rf -- "$T"' EXIT
cd "$T"; mkdir -p crates/velc-sort/src bins
cp "$B/rust-toolchain.toml" .
cp "$B/crates/velc-sort/src/lib.rs" crates/velc-sort/src/lib.rs
cp crates/velc-sort/src/lib.rs base.rs
patch -s -p1 < "$D/sort-floyd-c24cb80-no-pins.patch"
cp crates/velc-sort/src/lib.rs candidate.rs
for p in base candidate; do
  printf '#![no_std]\n#[path="%s.rs"] mod sort;\n' "$p" >"$p-main.rs"
  args=(--crate-name sortbench --crate-type lib --emit obj --edition 2021 -Ccodegen-units=1 -Copt-level=3 -Cpanic=abort -Crelocation-model=pic -Ctarget-cpu=x86-64 -Cforce-unwind-tables=no "$p-main.rs")
  rustc "${args[@]}" --extern "vstd=$VERUS_DIR/libvstd.rlib" -L "dependency=$VERUS_DIR" -o "$p.o"
done
verus --compile "${args[@]}" -o proven.o
cmp proven.o candidate.o
cp "$A/libvelc-units.a" support.a; ar p support.a velc.o > core.o
objcopy --localize-symbol=qsort --localize-symbol=__qsort_r --localize-symbol=qsort_r --localize-symbol=bsearch core.o velc.o
ar rcsD support.a velc.o
cc="$MUSL_PREFIX/bin/musl-gcc"
"$cc" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -c "$D/fixture.c" -o app.o
ld -static -z noexecstack "$A/crt1.o" app.o base.o support.a -o bins/before
ld -static -z noexecstack "$A/crt1.o" app.o candidate.o support.a -o bins/after
cp bins/before bins/aa; cmp bins/before bins/aa
"$cc" -static app.o -o bins/musl
cc -no-pie app.o -o bins/glibc
python3 "$D/timing-with-wide.py" bins "${REPEATS:-13}" "${3:?absolute output CSV path}"
