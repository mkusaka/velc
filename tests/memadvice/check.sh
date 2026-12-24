#!/usr/bin/env bash
# Only owned 1-2 page anonymous maps and one freshly created private file.
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
r=$(realpath "${1:-target/velc}")
m="$MUSL_PREFIX/bin/musl-gcc"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
"$m" -O2 -fPIE -Wall -Wextra -Werror -c tests/memadvice/smoke.c -o "$d/app.o"
"$m" -static -no-pie "$d/app.o" -o "$d/musl"
ld -static -z noexecstack -Map "$d/archive.map" "$r/crt1.o" "$d/app.o" "$r/libvelc.a" -o "$d/velc"
grep -Fq 'libvelc.a(memadvice.o)' "$d/archive.map";[[ -z $(nm -u "$d/velc") ]]
! readelf -lWd "$r/libc.so"|grep -Eq 'NEEDED|INTERP'
ar p "$r/libvelc.a" memadvice.o >"$d/archive-member.o"
readelf -Ws "$d/archive-member.o"|awk '$8=="madvise" && $5=="WEAK" && $6=="DEFAULT"{pub=$2;pubi=$7;ok+=1}
 $8=="__madvise" && $5=="GLOBAL" && $6=="HIDDEN"{priv=$2;privi=$7;ok+=1} END{exit !(ok==2 && pub==priv && pubi==privi)}'
for so in "$MUSL_SO" "$r/libc.so";do
 readelf --dyn-syms -W "$so"|awk '$8=="madvise" && $5=="WEAK" && $6=="DEFAULT" && $7!="UND"{x+=1} $8=="__madvise"{x-=10} END{exit x!=1}'
done
"$m" -pie "-Wl,--dynamic-linker,$d/loader" "$d/app.o" -o "$d/owned"
[[ $(readelf -dW "$d/owned"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p') == libc.so ]]
before=$(sha256sum "$d/owned")
for owner in musl velc;do
  so="$MUSL_SO";if [[ $owner == velc ]];then so="$r/libc.so";fi
  ln -sfn "$(realpath "$so")" "$d/loader"
  for form in static owned;do
    exe="$d/$owner";if [[ $form == owned ]];then exe="$d/owned";fi
    w="$d/$owner-$form-base";mkdir "$w";rc=0
    (cd "$w"&&timeout --kill-after=2 12 env -i LC_ALL=C "$exe")>"$w/out"||rc=$?
    [[ $rc == 81 && $(sha256sum "$d/owned") == "$before" ]];cmp "$d/musl-static-base/out" "$w/out"
  done
done
for lang in c c++;do
 if [[ $lang == c ]];then compiler=cc;std=c11;else compiler=c++;std=c++17;fi
 "$compiler" -x "$lang" -std="$std" -D_GNU_SOURCE -nostdinc -Iabi/musl/include -Werror -Wall -Wextra -c tests/memadvice/sdk.c -o "$d/sdk-$lang.o"
 [[ $(nm -u "$d/sdk-$lang.o"|awk '{print $2}'|sort|xargs) == 'madvise mincore mlock mlock2 msync munlock posix_madvise' ]]
done
echo "PASS native memory advice: same-object static and owned PIE; $(cat "$d/velc-owned-base/out")"
