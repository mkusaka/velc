#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
core=$(realpath "${1:-target/velc}");cc=$MUSL_PREFIX/bin/musl-gcc;d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
mkdir "$d/tree";python3 - "$d/tree" <<'PY'
from pathlib import Path as P
import sys
p=P(sys.argv[1])
for i in range(260):(p/('n%0*d.dat'%(2+(i%4),i))).write_bytes(b'')
(p/'other').mkdir();(p/'zzz').write_bytes(b'a')
PY
"$cc" -std=c11 -O2 -Wall -Wextra -Werror -DFAULT -fno-builtin -fno-pie -c tests/scandir/smoke.c -o "$d/app.o"
wrap=(-Wl,--wrap=calloc,--wrap=malloc,--wrap=realloc,--wrap=free)
"$cc" -static -no-pie "${wrap[@]}" "$d/app.o" -o "$d/musl"
ld -static -z noexecstack --wrap=calloc --wrap=malloc --wrap=realloc --wrap=free -Map="$d/map" "$core/crt1.o" "$d/app.o" "$core/libvelc.a" -o "$d/velc"
grep -Fq 'libvelc.a(dirfd.o)' "$d/map"; test -z "$(nm -u "$d/velc")"
printf '%s\n' 'scandir allocation failures checked=270; successful transfers=261' >"$d/expected-fault-summary"
for side in musl velc;do
 (cd "$d" && "./$side" tree) >"$d/$side.log" 2>"$d/$side.err"
 cmp "$d/expected-fault-summary" "$d/$side.err"
done
cmp "$d/musl.log" "$d/velc.log"
echo 'PASS scandir exact 270 allocation failures, 261 successful transfers on both static providers'
if [[ ${VELC_SCANDIR_STATIC_ONLY:-0} != 1 ]];then
 "$cc" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -pie "-Wl,--dynamic-linker,$d/chosen" tests/scandir/smoke.c -o "$d/app"
 test "$(readelf -dW "$d/app"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p')" = libc.so
 for side in musl velc;do loader="$MUSL_SO"; if [[ $side == velc ]];then loader="$core/libc.so";fi; ln -sfn "$(realpath "$loader")" "$d/chosen";(cd "$d"&&./app tree) >"$d/$side.pie";cmp "$d/musl.log" "$d/$side.pie";done
fi
cat "$d/velc.log";echo 'PASS scandir native fixture: generated names, alphasort/versionsort, owned entries, failure cleanup and POSIX records'
