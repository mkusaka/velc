#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
core=$(realpath "${1:-target/velc}");cc="$MUSL_PREFIX/bin/musl-gcc";u="$VELC_REFS/libc-test/src"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
test "$(git -C "$u/.." rev-parse HEAD)" = 18e28496adee3d84fefdda6efcb9c5b8996a2398
(cd "$u";sha256sum -c --quiet <<'LOCK'
7f9b91d115013fa3f4d08bc2d785dc42f3183b2b15c7d3163da38bb2fadebb11  regression/pthread_atfork-errno-clobber.c
ba0708a30386d0a4815ac141d8f5041d4eedb7c42e376231b48087733857a0d5  common/setrlim.c
efb1ccda4d9de7c83528838eb60357b6e4cf82da14dfaf79c3b68ea866da55d7  common/print.c
LOCK
)
"$cc" -std=c11 -O2 -Wall -Wextra -Werror -fPIE -fno-builtin -c tests/atfork/smoke.c -o "$d/smoke.o"
"$cc" -std=c11 -D_POSIX_C_SOURCE=200809L -O2 -Wall -Wextra -Werror -fPIE -fno-builtin -c tests/atfork/oom.c -o "$d/oom.o"
ld -static -z noexecstack --defsym=__velc_malloc=registry_allocate "$core/crt1.o" "$d/oom.o" "$core/libvelc.a" -o "$d/oom"
timeout 15 "$d/oom"
rc=0; timeout 15 "$d/oom" control || rc=$?
test "$rc" = 2
echo "atfork without allocation failure: exit $rc"
for f in regression/pthread_atfork-errno-clobber common/print common/setrlim;do "$cc" -O2 -fPIE -I"$u/common" -c "$u/$f.c" -o "$d/${f##*/}.o";done
for suite in smoke upstream;do
 in=("$d/smoke.o");if [[ $suite = upstream ]];then in=("$d/pthread_atfork-errno-clobber.o" "$d/print.o" "$d/setrlim.o");fi
 "$cc" -static -no-pie "${in[@]}" -o "$d/musl"
 ld -static -z noexecstack -Map="$d/map" "$core/crt1.o" "${in[@]}" "$core/libvelc.a" -o "$d/velc"
 grep -Fq 'libvelc.a(process-' "$d/map";test -z "$(nm -u "$d/velc")"
 "$cc" -pie "-Wl,--dynamic-linker,$d/provider" "${in[@]}" -o "$d/pair"
 test "$(readelf -dW "$d/pair"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p')" = libc.so
 for a in musl velc;do so="$MUSL_SO";if [[ "$a" = velc ]];then so="$core/libc.so";fi;ln -sfn "$(realpath "$so")" "$d/provider"
  for k in static dynamic;do p="$d/$a";if [[ $k = dynamic ]];then p="$d/pair";fi
    rc=0;timeout 20 env -i LC_ALL=C "$p" >"$d/$a.$k" 2>&1 ||rc=$?
    if [[ $suite = upstream && $EUID -eq 0 ]];then
       # Privileged processes may bypass RLIMIT_NPROC. This is recorded as a reference limitation, not as passing.
       if [[ $rc = 1 ]];then grep -q 'fork succeeded despite rlimit' "$d/$a.$k";else test "$rc" = 0;fi
    else test "$rc" = 0;fi
    echo "$rc" >"$d/$a.$k.status"
  done
 done
 for a in musl velc;do for k in static dynamic;do cmp "$d/musl.static" "$d/$a.$k";cmp "$d/musl.static.status" "$d/$a.$k.status";done;done
 if [[ $suite = upstream ]]; then echo "pinned atfork upstream paired exit $(cat "$d/musl.static.status")";fi
done
echo "PASS pthread_atfork: live parent/child/failure callback snapshots, _Fork bypass, concurrent registrations, OOM, identical owned interpreters"
