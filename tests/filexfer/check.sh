#!/usr/bin/env bash
# No effects beyond the private regular files created by the test executable.
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
r=$(realpath "${1:-target/velc}")
m="$MUSL_PREFIX/bin/musl-gcc"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
"$m" -O2 -fPIE -Wall -Wextra -Werror -c tests/filexfer/smoke.c -o "$d/app.o"
"$m" -static -no-pie "$d/app.o" -o "$d/musl"
ld -static -z noexecstack -Map "$d/archive.map" "$r/crt1.o" "$d/app.o" "$r/libvelc.a" -o "$d/velc"
grep -Fq 'libvelc.a(filexfer.o)' "$d/archive.map";[[ -z $(nm -u "$d/velc") ]]
! readelf -lWd "$r/libc.so"|grep -Eq 'NEEDED|INTERP'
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
    [[ $rc == 79 && $(sha256sum "$d/owned") == "$before" ]];cmp "$d/musl-static-base/out" "$w/out"
  done
done
for lang in c c++;do
 if [[ $lang == c ]];then compiler=cc;std=c11;else compiler=c++;std=c++17;fi
 "$compiler" -x "$lang" -std="$std" -D_GNU_SOURCE -D_LARGEFILE64_SOURCE -nostdinc -Iabi/musl/include -Werror -Wall -Wextra -c tests/filexfer/sdk.c -o "$d/sdk-$lang.o"
 [[ $(nm -u "$d/sdk-$lang.o"|awk '{print $2}'|sort|xargs) == 'copy_file_range fallocate posix_fadvise posix_fallocate readahead sendfile sync_file_range' ]]
done
echo "PASS native file transfer: same-object static and owned PIE with bounded private regular files, range allocation and both errno policies"
