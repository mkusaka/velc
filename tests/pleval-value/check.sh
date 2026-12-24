#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
src="$here/../../crates/velc-pleval/src/value.rs"
test "$#" = 1 || { printf 'Usage: %s FRESH_OUTPUT_DIRECTORY\n' "$0" >&2; exit 2; }
out=$1
mkdir -- "$out"; cd -- "$out"; out=$PWD
: "${VELC_PLEVAL_MUSL_PREFIX:?Set VELC_PLEVAL_MUSL_PREFIX}"
: "${VELC_PLEVAL_VERUS_DIR:?Set VELC_PLEVAL_VERUS_DIR}"
: "${VELC_PLEVAL_RUST_BIN:?Set VELC_PLEVAL_RUST_BIN}"
m=$(realpath -- "$VELC_PLEVAL_MUSL_PREFIX")
v=$(realpath -- "$VELC_PLEVAL_VERUS_DIR")
b=$(realpath -- "$VELC_PLEVAL_RUST_BIN")
test "$(sha256sum "$m/lib/libc.a" | cut -d' ' -f1)" = c9fec8b16716f16a11c2e757edbc0cfd1ee5bbd132141f68d2f960781662627d
"$v/verus" --version >verus-version.log
"$b/rustc" --version >rustc-version.log
grep -Fq 'Version: 0.2026.12.13.c2ee748' verus-version.log
grep -Fq 'rustc 1.100.1 (20ddd0171' rustc-version.log
f=(--edition 2024 --crate-name velc_pleval_value --crate-type lib -Copt-level=3 -Cpanic=abort -Crelocation-model=pic -Ccodegen-units=1 --emit=obj)
vstd=(--extern "vstd=$v/libvstd.rlib" -L"dependency=$v")
"$b/rustfmt" --check --edition 2024 "$src" "$here/probe.rs"
"$v/verus" --no-cheating --output-json --compile "${f[@]}" "$here/probe.rs" -o verified.o >verify.json 2>verify.stderr
"$b/rustc" "${f[@]}" "${vstd[@]}" "$here/probe.rs" -o ordinary.o
cmp verified.o ordinary.o
"$b/clippy-driver" "${f[@]}" "${vstd[@]}" "$here/probe.rs" -o lint.o -D warnings
nm -g --defined-only verified.o >test-exports
grep -Fq ' T velc_pleval_test_binary' test-exports
grep -Fq ' T velc_pleval_test_literal' test-exports
grep -Fq ' T velc_pleval_test_decimal' test-exports
if grep -Eq '[[:blank:]]__pleval$' test-exports; then exit 1; fi
"$m/bin/musl-gcc" -std=c11 -O2 -fno-builtin -fno-pie -Wall -Wextra -Werror -c "$here/fixture.c" -o fixture.o
"$m/bin/musl-gcc" -static -no-pie -Wl,-Map,native.map fixture.o verified.o -o native
readelf -lW native >native.headers
nm -u native >native.undefined
test ! -s native.undefined
if grep -Eq '^[[:space:]]*(INTERP|DYNAMIC)[[:space:]]' native.headers; then exit 1; fi
grep -F 'libc.a(pleval.lo)' native.map >owned-reference
nm -u fixture.o >fixture.undefined
grep -Eq '[[:blank:]]U __pleval$' fixture.undefined
rc=0; env -i LC_ALL=C TZ=UTC ./native >native.stdout 2>native.stderr || rc=$?
printf '%s\n' "$rc" >native.exit
test "$rc" = 0; test ! -s native.stderr
grep -Fxq '2602 bounded value comparisons; failures=0' native.stdout
for variant in wrap divzero decimal reserved; do
    dir="$out/change-$variant"
    mkdir -p "$dir/crates/velc-pleval/src" "$dir/tests/pleval-value"
    cp -- "$here/probe.rs" "$dir/tests/pleval-value/"
    python3 - "$src" "$dir/crates/velc-pleval/src/value.rs" "$variant" <<'PY'
from pathlib import Path
from sys import argv
inp, out, variant=argv[1:]
old,new={
    "wrap": ("let x = a.wrapping_add(b);", "let x = a.wrapping_sub(b);"),
    "divzero": ("BinOp::Divide => a.checked_div(b),", "BinOp::Divide => if b == 0 { Some(0) } else { a.checked_div(b) },"),
    "decimal": ("s.checked_add(u64::from(digit))", "s.checked_add(u64::from(digit)+1)"),
    "reserved": ("Some(u64::MAX) => Literal::ReservedMax,", "Some(u64::MAX) => Literal::Overflow,"),
}[variant]
s=Path(inp).read_text()
assert s.count(old)==1, variant
Path(out).write_text(s.replace(old,new))
PY
    rc=0
    "$v/verus" --no-cheating --output-json --compile "${f[@]}" "$dir/tests/pleval-value/probe.rs" -o "$dir/probe.o" >"$dir/verus.json" 2>"$dir/verus.stderr" || rc=$?
    printf '%s\n' "$rc" >"$dir/verus.exit"
    test "$rc" = 1; test ! -e "$dir/probe.o"
    grep -Eq 'postcondition not satisfied|assertion failed' "$dir/verus.stderr"
    python3 - "$dir/verus.json" <<'PY'
import json,sys
r=json.load(open(sys.argv[1]))["verification-results"]
assert r["is-verifying-entire-crate"] and not r["encountered-vir-error"] and not r["success"] and r["errors"] > 0
PY
    printf 'rejected proof mutation: %s\n' "$variant"
done
sha256sum verified.o ordinary.o >object.sha256
cat native.stdout
python3 - <<'PY'
import json
r=json.load(open("verify.json"))["verification-results"]
assert r["success"] and r["errors"]==0 and r["is-verifying-entire-crate"]
print(f"local value proof: {r['verified']} verified, {r['errors']} errors")
PY
