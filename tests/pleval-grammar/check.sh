#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
src="$here/../../crates/velc-pleval/src"
test "$#" = 1 || { printf 'Usage: %s FRESH_OUTPUT_DIRECTORY\n' "$0" >&2; exit 2; }
mkdir -- "$1"; cd -- "$1"; out=$PWD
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
f=(--edition 2024 --crate-name velc_pleval_grammar --crate-type lib -Copt-level=3 -Cpanic=abort -Crelocation-model=pic -Ccodegen-units=1 --emit=obj)
vstd=(--extern "vstd=$v/libvstd.rlib" -L"dependency=$v")
export VELC_PLEVAL_GRAMMAR_CASES="$out/cases.rs"
python3 "$here/cases.py" "$out"
"$b/rustfmt" --check --edition 2024 "$src/grammar.rs" "$here/probe.rs" "$here/verify.rs"
"$v/verus" --no-cheating --output-json --compile "${f[@]}" "$here/probe.rs" -o verified.o >verify.json 2>verify.stderr
"$b/rustc" "${f[@]}" "${vstd[@]}" "$here/probe.rs" -o ordinary.o
cmp verified.o ordinary.o
"$b/clippy-driver" "${f[@]}" "${vstd[@]}" "$here/probe.rs" -o lint.o -D warnings
nm -g --defined-only verified.o >test-exports
grep -Fq ' T velc_pleval_test_grammar' test-exports
if grep -Eq '[[:blank:]]__pleval$' test-exports; then exit 1; fi
"$m/bin/musl-gcc" -std=c11 -O2 -fno-builtin -fno-pie -Wall -Wextra -Werror -I "$out" -c "$here/fixture.c" -o fixture.o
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
grep -Fxq '3059 normal grammar comparisons matched' native.stdout
for variant in terminal width precedence fuel select; do
    dir="$out/change-$variant"
    mkdir -p "$dir/crates/velc-pleval/src" "$dir/tests/pleval-grammar"
    cp -- "$here/probe.rs" "$dir/tests/pleval-grammar/"
    cp -- "$src/value.rs" "$dir/crates/velc-pleval/src/"
    python3 - "$src/grammar.rs" "$dir/crates/velc-pleval/src/grammar.rs" "$variant" <<'PY'
from pathlib import Path
from sys import argv
inp,out,variant=argv[1:]
old,new={
    "terminal": ("{ Some(at + 1) } else { None }", "{ Some(at) } else { None }"),
    "width": ("Some((op, after + 1))", "Some((op, after + 2))"),
    "precedence": ("BinOp::Add | BinOp::Subtract => 5,", "BinOp::Add | BinOp::Subtract => 4,"),
    "fuel": ("let q = match bin(s, after, n, rank, fuel - 1)", "let q = match bin(s, after, n, rank, fuel)"),
    "select": ("value: if a.value == 0 { no.value } else { yes.value },", "value: if a.value == 0 { yes.value } else { no.value },"),
}[variant]
s=Path(inp).read_text()
if variant=="precedence":
    p=s.index("fn precedence(")
    head,s=s[:p],s[p:]
else:
    head=""
assert s.count(old)==1, (variant,s.count(old))
Path(out).write_text(head+s.replace(old,new))
PY
    rc=0
    "$v/verus" --no-cheating --output-json --compile "${f[@]}" "$dir/tests/pleval-grammar/probe.rs" -o "$dir/probe.o" >"$dir/verus.json" 2>"$dir/verus.stderr" || rc=$?
    printf '%s\n' "$rc" >"$dir/verus.exit"
    test "$rc" = 1; test ! -e "$dir/probe.o"
    case "$variant" in
        fuel) diagnostic='could not prove termination' ;;
        width) diagnostic='possible arithmetic underflow/overflow|postcondition not satisfied' ;;
        *) diagnostic='postcondition not satisfied' ;;
    esac
    grep -Eq "$diagnostic" "$dir/verus.stderr"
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
print(f"local grammar + value proofs: {r['verified']} verified, {r['errors']} errors")
PY
