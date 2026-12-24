#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
r=$(realpath "${1:-target/velc}");m="$MUSL_PREFIX/bin/musl-gcc"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
"$m" -O2 -fPIE -Wall -Wextra -Werror -c tests/statx/smoke.c -o "$d/app.o"
"$m" -static -no-pie "$d/app.o" -o "$d/musl"
ld -static -z noexecstack -Map "$d/map" "$r/crt1.o" "$d/app.o" "$r/libvelc.a" -o "$d/velc"
! readelf -ldW "$d/velc"|grep -Eq 'NEEDED|INTERP'
grep -Fq 'libvelc.a(posix.o)' "$d/map";[[ -z $(nm -u "$d/velc") ]]
! readelf -ldW "$r/libc.so"|grep -Eq 'NEEDED|INTERP'
"$m" -pie "-Wl,--dynamic-linker,$d/loader" "$d/app.o" -o "$d/owned"
[[ $(readelf -dW "$d/owned"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p') == libc.so ]]
before=$(sha256sum "$d/owned")
for i in musl velc;do
 so="$r/libc.so";if [[ $i == musl ]];then so="$MUSL_SO";fi
 ln -sfn "$(realpath "$so")" "$d/loader"
 for f in static owned;do
  x="$d/$i";if [[ $f == owned ]];then x="$d/owned";fi
  w="$d/$i-$f-cwd";mkdir "$w"
  rc=0;(cd "$w" && timeout --kill-after=2 12 env -i LC_ALL=C "$x") >"$d/$i-$f.out"||rc=$?
  [[ $rc == 94 && $(sha256sum "$d/owned") == "$before" ]];cmp "$d/musl-static.out" "$d/$i-$f.out"
 done
done
for lang in c c++;do
 if [[ $lang == c ]];then compiler=cc;std=c11;else compiler=c++;std=c++17;fi
 opts=(-x "$lang" -std="$std" -D_GNU_SOURCE -nostdinc -Werror -Wall -Wextra -c tests/statx/sdk.c)
 "$compiler" "${opts[@]}" -Iabi/musl/include -o "$d/sdk.o"
 "$compiler" "${opts[@]}" -I"$MUSL_PREFIX/include" -o "$d/ref.o"
 cmp "$d/sdk.o" "$d/ref.o"
done
mkdir "$d/legacy"
cp crates/velc-posix/src/{standalone,checks,posix}.rs "$d/legacy/"
# Force ENOSYS only at the real statx syscall boundary in a private object,
# preserving the entire original conversion and fstatat implementation.
python3 - "$d/legacy/posix.rs" <<'PYFIX'
import re, sys
from pathlib import Path
p=Path(sys.argv[1]); a=p.read_text()
b,n=re.subn(r'(pub unsafe extern "C" fn statx\([\s\S]*?\{)\s*let raw = sys5\([\s\S]*?\);',
              lambda m:m.group(1)+chr(10)+"    let _ = mask;"+chr(10)+"    let raw = raw_error(checks::ENOSYS);",a,count=1)
assert n==1 and b!=a
p.write_text(b)
PYFIX
opts=(--crate-name velc_posix --crate-type lib --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -D warnings)
verus --output-json --compile "${opts[@]}" -o "$d/legacy.o" "$d/legacy/standalone.rs" >"$d/legacy.json"
python3 verification/static.py posix "$d/legacy.json"
rustc "${opts[@]}" --extern "vstd=$VERUS_DIR/libvstd.rlib" -L "dependency=$VERUS_DIR" -o "$d/legacy-rustc.o" "$d/legacy/standalone.rs"
cmp "$d/legacy.o" "$d/legacy-rustc.o"
"$m" -O2 -fPIE -Wall -Wextra -Werror -DVELC_TEST_LEGACY -c tests/statx/smoke.c -o "$d/legacy-fixture.o"
ld -static -z noexecstack "$r/crt1.o" "$d/legacy-fixture.o" "$d/legacy.o" "$r/libvelc.a" -o "$d/legacy-velc"
w="$d/legacy-cwd";mkdir "$w";rc=0
(cd "$w" && timeout --kill-after=2 12 env -i LC_ALL=C "$d/legacy-velc")>"$w/out"||rc=$?
[[ $rc == 94 ]];cmp "$d/musl-static.out" "$w/out"
sed -i 's/{ raw_errno(raw)==ENOSYS }/{ raw_errno(raw)==EINVAL }/' "$d/legacy/checks.rs"
if verus --output-json --compile "${opts[@]}" -o "$d/mutation.o" "$d/legacy/standalone.rs" >"$d/mutation.json" 2>"$d/mutation.err";then exit 1;fi
[[ ! -f "$d/mutation.o" ]];grep -q 'postcondition not satisfied' "$d/mutation.err"
echo "PASS native $(cat "$d/velc-owned.out"); same-object static and owned PIE"
