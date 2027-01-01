#!/usr/bin/env bash
# Insert a real store in the supported branch; leave every specification alone.
set -euo pipefail
lib=$(realpath "${1:?native library directory}")
musl=$(realpath "${2:?pinned musl prefix}")
verus=$(realpath "${3:?Verus directory}")
cd "$(dirname "$0")/../.."
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
case $(uname -sm) in
    'Linux x86_64') archive=$lib/libvelc.a; flags=() ;;
    'Linux aarch64') archive=$lib/libc.a; flags=(-Ctarget-feature=-outline-atomics -Cforce-unwind-tables=no) ;;
    *) exit 2 ;;
esac
python3 - "$d/wrong.rs" <<'PY'
from pathlib import Path
import sys
source = Path('crates/velc-confquery/src/standalone.rs').read_text()
old = '        Some(r) => r,\n'
assert source.count(old) == 1
Path(sys.argv[1]).write_text(source.replace(old, '        Some(r) => { set_errno(22); r },\n'))
PY
crates=(python3 tools/crates.py --plain --out "$d/crates" --verus "$verus")
"${crates[@]}"
mapfile -t imports < <("${crates[@]}" --imports rustc) && wait $!
rustc "${imports[@]}" --extern "vstd=$verus/libvstd.rlib" -L "dependency=$verus" \
    --crate-name velc_confquery --crate-type=lib --edition 2024 --emit=obj -Dwarnings \
    -Ccodegen-units=1 -Cmetadata=velc -Copt-level=3 -Cpanic=abort -Crelocation-model=pic \
    "${flags[@]}" "$d/wrong.rs" -o "$d/wrong.o"
"$musl/bin/musl-gcc" -std=c11 -O2 -fno-builtin -Wall -Wextra -Werror \
    -c tests/confquery/no-store.c -o "$d/app.o"
"$musl/bin/musl-gcc" -static -no-pie "$d/app.o" -o "$d/musl"
ld -static -z noexecstack "$lib/crt1.o" "$d/app.o" "$archive" -o "$d/good"
ld -static -z noexecstack "$lib/crt1.o" "$d/app.o" "$d/wrong.o" "$archive" -o "$d/bad"
env -i "$d/musl" >"$d/musl.out"
env -i "$d/good" >"$d/good.out"
cmp "$d/musl.out" "$d/good.out"
grep -Fx 'supported -1: pathconf errno=16, fpathconf errno=16' "$d/good.out"
rc=0; env -i "$d/bad" >"$d/bad.out" || rc=$?
test "$rc" = 17
grep -Fx 'supported -1: pathconf errno=22, fpathconf errno=22' "$d/bad.out"
echo 'PASS executing-only supported-selector errno store refused'
