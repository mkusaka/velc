#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname "$0")" && pwd)
source "$here/../../tools/env.sh"
core=$(realpath "${1:-$ROOT/target/velc}")
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
m="$MUSL_PREFIX/lib"
cc="$MUSL_PREFIX/bin/musl-gcc"
"$cc" -O2 -fPIE -fno-builtin -Wall -Wextra -Werror -std=c11 -c "$here/fixture.c" -o "$t/same.o"
wrap=(--wrap=socket --wrap=connect --wrap=send --wrap=open --wrap=time --wrap=getpid)
for p in musl velc; do
    lib="$m/libc.a"; crt="$m/crt1.o"
    if [[ $p = velc ]]; then lib="$core/libvelc.a"; crt="$core/crt1.o"; fi
    ld -static -z noexecstack "${wrap[@]}" -Map="$t/$p.map" "$crt" "$t/same.o" "$lib" -o "$t/$p"
    sed -n 's/^LOAD //p' "$t/$p.map" | cmp - <(printf '%s\n' "$crt" "$t/same.o" "$lib")
    test -z "$(nm -u "$t/$p")"
    if readelf -lW "$t/$p" | grep -Eq 'INTERP|DYNAMIC'; then exit 1; fi
    for symbol in socket connect send open time getpid; do
        nm "$t/$p" | awk -v expected="__wrap_$symbol" '$NF==expected {ok++}END{exit ok!=1}'
    done
    # The fixture independently refuses to exercise dispatch if its
    # child-local seccomp guard cannot be installed.
    timeout --kill-after=1s 8s env -i LC_ALL=C "$t/$p" >"$t/$p.out"
done
cmp "$t/musl.out" "$t/velc.out"
for lib in "$m/libc.a" "$core/libvelc.a" "$m/libc.so" "$core/libc.so"; do
    readelf -Ws "$lib" | awk '
        $4=="FUNC" && $6=="DEFAULT" && $7!="UND" {
            if($5=="WEAK" && $NF=="vsyslog") v++;
            if($5=="GLOBAL" && ($NF=="syslog" || $NF=="setlogmask" || $NF=="openlog" || $NF=="closelog")) s[$NF]++;
        }
        END{exit (!v || length(s)!=4)}'
done
for headers in "$MUSL_PREFIX/include" "$ROOT/abi/musl/include"; do
    printf '#define _GNU_SOURCE 1\n#include <syslog.h>\n#include <sys/syslog.h>\nvoid(*p)(int,const char*,va_list)=vsyslog;\nint f(void){return LOG_FAC(LOG_MAKEPRI(LOG_LOCAL3,LOG_ERR));}\n' |
        cc -x c -std=c11 -nostdinc -I"$headers" -Wall -Wextra -Werror -fsyntax-only -
    printf '#include <syslog.h>\n#include <sys/syslog.h>\nvoid(*p)(int,const char*,...)=syslog;\n' |
        c++ -x c++ -std=c++17 -nostdinc -I"$headers" -Wall -Wextra -Werror -fsyntax-only -
done
cat "$t/velc.out"
sha256sum "$t/same.o"

# Unlike the positive sender fixture, execute this same unwrapped PIE through
# both real interpreters. Its own syscall guard is installed before any call.
"$cc" -std=c11 -Wall -Wextra -Werror -O2 -fPIE -fno-builtin -c "$here/masked.c" -o "$t/masked.o"
"$cc" -pie -Wl,--dynamic-linker,"$core/libc.so" "$t/masked.o" -o "$t/masked"
readelf -lW "$t/masked" | grep -F "[Requesting program interpreter: $core/libc.so]" >/dev/null
test "$(readelf -dW "$t/masked" | grep -c '(NEEDED)')" = 1
readelf -dW "$t/masked" | grep -F 'Shared library: [libc.so]' >/dev/null
timeout 5 env -i LC_ALL=C "$t/masked" >"$t/owned-masked"
timeout 5 env -i LC_ALL=C "$MUSL_SO" "$t/masked" >"$t/musl-masked"
cmp "$t/owned-masked" "$t/musl-masked"
grep -Fx 'PASS masked syslog and invalid priority; no transport permitted' "$t/owned-masked"
