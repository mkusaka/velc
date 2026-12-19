#!/usr/bin/env bash
# Environment and catalog files exist only in the new private per-arm directory.
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
r=$(realpath "${1:-target/velc}")
m="$MUSL_PREFIX/bin/musl-gcc"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
"$m" -O2 -fPIE -Wall -Wextra -Werror -c tests/cat/smoke.c -o "$d/app.o"
"$m" -O2 -fPIE -Wall -Wextra -Werror -c tests/cat/secure.c -o "$d/secure.o"
"$m" -static -no-pie "$d/app.o" -o "$d/musl"
ld -static -z noexecstack -Map "$d/archive.map" "$r/crt1.o" "$d/app.o" "$r/libvelc.a" -o "$d/velc"
ld -static -z noexecstack --wrap=__getauxval "$r/crt1.o" "$d/app.o" "$d/secure.o" "$r/libvelc.a" -o "$d/secure"
grep -Fq 'libvelc.a(cat.o)' "$d/archive.map";[[ -z $(nm -u "$d/velc") ]]
! readelf -lWd "$r/libc.so"|grep -Eq 'NEEDED|INTERP'
"$m" -pie "-Wl,--dynamic-linker,$d/loader" "$d/app.o" -o "$d/owned"
[[ $(readelf -dW "$d/owned"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p') == libc.so ]]
before=$(sha256sum "$d/owned")
run(){
 local want=$1 dir=$2 exe=$3 rc=0
 shift 3;mkdir "$dir";(cd "$dir"&&timeout --kill-after=2 12 env -i LC_ALL=C "$exe" "$@")>"$dir/out"||rc=$?
 [[ $rc == "$want" ]]||{ cat "$dir/out";echo "$exe expected $want got $rc" >&2;return 1;}
}
for owner in musl velc;do
  so="$MUSL_SO";if [[ $owner == velc ]];then so="$r/libc.so";fi
  ln -sfn "$(realpath "$so")" "$d/loader"
  for form in static owned;do
    exe="$d/$owner";if [[ $form == owned ]];then exe="$d/owned";fi
    work="$d/$owner-$form-base"
    run 76 "$work" "$exe"
    [[ $(sha256sum "$d/owned") == "$before" ]];cmp "$d/musl-static-base/out" "$work/out"
    if [[ $owner == velc ]];then run 77 "$d/$form-malformed" "$exe" --malformed;fi
  done
done
run 78 "$d/secure-base" "$d/secure" --secure
for lang in c c++;do
 if [[ $lang == c ]];then compiler=cc;std=c11;else compiler=c++;std=c++17;fi
 "$compiler" -x "$lang" -std="$std" -D_GNU_SOURCE -nostdinc -Iabi/musl/include -Werror -Wall -Wextra -c tests/cat/sdk.c -o "$d/sdk-$lang.o"
 [[ $(nm -u "$d/sdk-$lang.o"|awk '{print $2}'|sort|xargs) == 'catclose catgets catopen' ]]
done
echo "PASS native catalog: same-object static and owned PIE, isolated NLSPATH C/C.UTF-8, secure fail-closed and owned snapshot negatives"
