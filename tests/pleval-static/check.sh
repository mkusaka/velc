#!/usr/bin/env bash
set -euo pipefail
ulimit -c 0
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
src="$here/../../crates/velc-pleval/src"
test "$#" = 1 || { printf 'Usage: %s FRESH_OUTPUT_DIRECTORY\n' "$0" >&2; exit 2; }
mkdir -- "$1"; cd -- "$1"; out=$PWD
: "${VELC_PLEVAL_MUSL_PREFIX:?Set VELC_PLEVAL_MUSL_PREFIX}"
: "${VELC_PLEVAL_VERUS_DIR:?Set VELC_PLEVAL_VERUS_DIR}"
: "${VELC_PLEVAL_RUST_BIN:?Set VELC_PLEVAL_RUST_BIN}"
: "${VELC_PLEVAL_LIBC_TEST:?Set VELC_PLEVAL_LIBC_TEST}"
: "${VELC_PLEVAL_CANDIDATE_A:?Set VELC_PLEVAL_CANDIDATE_A}"
: "${VELC_PLEVAL_CANDIDATE_B:?Set VELC_PLEVAL_CANDIDATE_B}"
m=$(realpath -- "$VELC_PLEVAL_MUSL_PREFIX")
v=$(realpath -- "$VELC_PLEVAL_VERUS_DIR")
b=$(realpath -- "$VELC_PLEVAL_RUST_BIN")
u=$(realpath -- "$VELC_PLEVAL_LIBC_TEST")
a=$(realpath -- "$VELC_PLEVAL_CANDIDATE_A")
bb=$(realpath -- "$VELC_PLEVAL_CANDIDATE_B")
test "$(sha256sum "$m/lib/libc.a" | cut -d' ' -f1)" = c9fec8b16716f16a11c2e757edbc0cfd1ee5bbd132141f68d2f960781662627d
python3 - "$here/source-lock.json" "$u" <<'PY'
import hashlib,json,pathlib,subprocess,sys
pin=json.load(open(sys.argv[1])); src=pathlib.Path(sys.argv[2]); expected='18e28496adee3d84fefdda6efcb9c5b8996a2398'
assert pin['commit']==expected
assert subprocess.check_output(['git','-C',src,'rev-parse','HEAD'],text=True).strip()==expected
assert set(pin['files'])=={'src/musl/pleval.c','src/musl/pleval.mk','src/common/print.c','src/common/test.h'}
for filename,sha in pin['files'].items():
    committed=subprocess.check_output(['git','-C',src,'show',expected+':'+filename])
    assert hashlib.sha256(committed).hexdigest()==sha and (src/filename).read_bytes()==committed
PY
"$v/verus" --version >verus-version.log
"$b/rustc" --version >rustc-version.log
grep -Fq 'Version: 0.2026.12.27.fb52791' verus-version.log
grep -Fq 'rustc 1.100.1 (20ddd0171' rustc-version.log
f=(--edition 2024 --crate-name velc_pleval_static --crate-type lib -Copt-level=3 -Cpanic=abort -Crelocation-model=pic -Ccodegen-units=1 --emit=obj)
vstd=(--extern "vstd=$v/libvstd.rlib" -L"dependency=$v")
"$b/rustfmt" --check --edition 2024 "$src/standalone.rs"
"$v/verus" --no-cheating --output-json --compile "${f[@]}" "$src/standalone.rs" -o pleval.o >verify.json 2>verify.stderr
"$b/rustc" "${f[@]}" "${vstd[@]}" "$src/standalone.rs" -o ordinary.o
cmp pleval.o ordinary.o
"$b/clippy-driver" "${f[@]}" "${vstd[@]}" "$src/standalone.rs" -o lint.o -D warnings
sha256sum pleval.o ordinary.o >object.sha256
readelf -Ws pleval.o >standalone.symbols
grep -Eq 'FUNC +GLOBAL +HIDDEN +[0-9]+ +__pleval$' standalone.symbols
nm -u pleval.o >standalone.undefined
test "$(awk 'NF {print $NF}' standalone.undefined)" = __errno_location
cc="$m/bin/musl-gcc"
"$cc" -std=c11 -O2 -fno-builtin -Wall -Wextra -Werror -c "$here/fixture.c" -o fixture.o
"$cc" -std=c99 -D_POSIX_C_SOURCE=200809L -fno-builtin -frounding-math -O2 -w -I "$u/src/common" -c "$u/src/musl/pleval.c" -o upstream.o
"$cc" -std=c99 -D_POSIX_C_SOURCE=200809L -fno-builtin -frounding-math -O2 -I "$u/src/common" -c "$u/src/common/print.c" -o print.o
sha256sum fixture.o upstream.o print.o >inputs.sha256
for name in fixture upstream; do
    nm -u "$name.o" >"$name.undefined"
    grep -Eq ' +U __pleval$' "$name.undefined"
done
"$cc" -static -no-pie -Wl,-Map,fixture-musl.map fixture.o -o fixture-musl
"$cc" -static -no-pie -Wl,-Map,upstream-musl.map upstream.o print.o -o upstream-musl
grep -F 'libc.a(pleval.lo)' upstream-musl.map >musl-reference-owner
for profile in velc sse2 avx2; do
    mkdir "$profile"
    for name in crt1.o libvelc.a libc.so; do cmp "$a/target/$profile/$name" "$bb/target/$profile/$name"; done
    sha256sum "$a/target/$profile/"{crt1.o,libvelc.a,libc.so} >"$profile/reference.sha256"
    if nm -g --defined-only "$a/target/$profile/libvelc.a" | grep -Eq ' T __pleval$'; then exit 1; fi
    cp "$a/target/$profile/libvelc.a" "$profile/libvelc.a"
    ar rDs "$profile/libvelc.a" pleval.o
    ar p "$profile/libvelc.a" pleval.o >"$profile/extracted.o"; cmp "$profile/extracted.o" pleval.o
    ld -static -z noexecstack -Map="$profile/fixture.map" "$a/target/$profile/crt1.o" fixture.o "$profile/libvelc.a" -o "$profile/fixture"
    ld -static -z noexecstack -Map="$profile/upstream.map" "$a/target/$profile/crt1.o" upstream.o print.o "$profile/libvelc.a" -o "$profile/upstream"
    grep -F 'libvelc.a(pleval.o)' "$profile/upstream.map" >"$profile/owner"
done
for executable in fixture-musl upstream-musl {velc,sse2,avx2}/{fixture,upstream}; do
    label="${executable//\//-}"
    readelf -lW "$executable" >"$label.headers"
    test -z "$(nm -u "$executable")"
    if grep -Eq '^[[:space:]]*(INTERP|DYNAMIC)[[:space:]]' "$label.headers"; then exit 1; fi
    rc=0; env -i LC_ALL=C TZ=UTC "./$executable" >"$label.stdout" 2>"$label.stderr" || rc=$?
    printf '%s\n' "$rc" >"$label.exit"
    test "$rc" = 0 && test ! -s "$label.stderr"
    if [[ "$label" = *upstream* ]]; then
        test ! -s "$label.stdout"
    else
        grep -Fxq '44 owned prefix/value/errno checks passed' "$label.stdout"
        cmp "$label.stdout" fixture-musl.stdout
    fi
done
# Link only as an ABI visibility check, never execute this stub object/DSO.
cat > visibility-stub.c <<'C'
static int dummy;
__attribute__((visibility("hidden"))) int *__errno_location(void) { return &dummy; }
C
"$cc" -fPIC -fno-builtin -c visibility-stub.c -o visibility-stub.o
ld -shared --no-undefined -o private-check.so pleval.o visibility-stub.o
readelf --dyn-syms -W private-check.so >private-dynsym
readelf -Ws private-check.so >private-symbols
if grep -Eq '[[:blank:]]__pleval$' private-dynsym; then exit 1; fi
grep -Eq 'FUNC +LOCAL +DEFAULT +[0-9]+ +__pleval$' private-symbols
for mutation in span visibility; do
    mkdir "mut-$mutation"
    cp "$src/value.rs" "$src/grammar.rs" "mut-$mutation/"
    python3 - "$src/standalone.rs" "mut-$mutation/standalone.rs" "$mutation" <<'PY'
from pathlib import Path
from sys import argv
src,out,key=argv[1:]
s=Path(src).read_text()
a,b={
 "span":("if terminal == b';' { offset + 1 } else { offset }","if terminal == b';' { offset } else { offset }"),
 "visibility":('global_asm!(".hidden __pleval");',""),
}[key]
assert s.count(a)==1
Path(out).write_text(s.replace(a,b))
PY
done
rc=0; "$v/verus" --no-cheating --output-json --compile "${f[@]}" mut-span/standalone.rs -o mut-span/output.o >mut-span/verify.json 2>mut-span/verify.stderr || rc=$?
printf '%s\n' "$rc" >mut-span/verify.exit
test "$rc" = 1 && test ! -e mut-span/output.o
grep -Fq 'postcondition not satisfied' mut-span/verify.stderr
python3 - <<'PY'
import json
r=json.load(open('mut-span/verify.json'))['verification-results']
assert not r['encountered-vir-error'] and r['is-verifying-entire-crate'] and not r['success'] and r['errors']>0
PY
"$b/rustc" "${f[@]}" "${vstd[@]}" mut-visibility/standalone.rs -o mut-visibility/output.o 2>mut-visibility/rustc.stderr
ld -shared --no-undefined -o mut-visibility/check.so mut-visibility/output.o visibility-stub.o
readelf --dyn-syms -W mut-visibility/check.so >mut-visibility/dynsym
grep -Eq 'FUNC +GLOBAL +DEFAULT +[0-9]+ +__pleval$' mut-visibility/dynsym
printf 'span mutation rejected and omitted .hidden detectably exposes the prototype\n'
printf 'fixed static pleval role: musl and three private velc overlays match; 44 synthetic checks agree\n'
python3 - <<'PY'
import json
r=json.load(open("verify.json"))["verification-results"]
assert r["success"] and r["errors"]==0 and r["is-verifying-entire-crate"]
print(f"local static prototype + grammar + value proofs: {r['verified']} verified, {r['errors']} errors")
PY
