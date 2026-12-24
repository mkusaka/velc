#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
core=$(realpath "${1:-target/velc}");M="$MUSL_PREFIX/lib";d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
mkdir "$d/directory"
printf '%%Y-%%m-%%d\n' >"$d/iso"
printf '%%H:%%M:%%S\n' >"$d/times"
printf '%%A %%B %%d %%Y %%H:%%M %%z\n' >"$d/full"
printf '%%Y-%%m-%%d\n' >"$d/bad"
printf '\nDate=%%Y/%%m/%%d\n%%Y-%%m-%%d\n' >"$d/lines"
printf '%099d%%Y\n' 0 >"$d/chunks"
ccflags=(-nostdinc -isystem abi/musl/include -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIE)
for form in real controlled;do
    flags=();wrap=();if [[ $form == controlled ]];then flags=(-DCONTROL);wrap=(--wrap=fopen --wrap=clock_gettime);fi
    cc "${ccflags[@]}" "${flags[@]}" -c tests/getdate-ftime/matrix.c -o "$d/$form.o"
    ld -static -z noexecstack "${wrap[@]}" -o "$d/$form-musl" "$M/crt1.o" "$d/$form.o" "$M/libc.a"
    ld -static -z noexecstack "${wrap[@]}" -o "$d/$form-velc" "$core/crt1.o" "$d/$form.o" "$core/libvelc.a"
    run(){(cd "$d";env -i TZ=UTC0 LC_ALL=C "$@");}
    run "./$form-musl" >"$d/$form.ref"
    run "./$form-velc" >"$d/$form.got"
    cmp "$d/$form.ref" "$d/$form.got"
done
ld -pie -z noexecstack --dynamic-linker "$core/libc.so" -o "$d/pair" "$core/Scrt1.o" "$d/real.o" -L"$core" -lc
[[ $(readelf -dW "$d/pair"|awk '$2=="(NEEDED)"{print $NF}') == '[libc.so]' ]]
readelf -Wr "$d/pair" |grep -E 'R_X86_64_COPY .* getdate_err [+] 0$' >/dev/null
run ./pair >"$d/owned"
run "$M/libc.so" ./pair >"$d/pinned-pie"
cmp "$d/real.ref" "$d/owned";cmp "$d/real.ref" "$d/pinned-pie"
for provider in "$core/libc.so" "$M/libc.so";do
    readelf --dyn-syms -W "$provider" | awk '
        $4=="FUNC" && $5=="GLOBAL" && $6=="DEFAULT" && ($8=="getdate"||$8=="ftime") {a++}
        $3==4 && $4=="OBJECT" && $5=="GLOBAL" && $6=="DEFAULT" && $8=="getdate_err" {b++}
        END {exit a!=2 || b!=1}'
done
for inc in "$ROOT/abi/musl/include" "$MUSL_PREFIX/include";do
    for kind in c:c11 c++:c++17;do
        lang=${kind%%:*};std=${kind#*:};compiler=$lang;[[ $lang != c ]] || compiler=cc
        printf '#include <sys/timeb.h>\n#include <time.h>\nstruct tm *(*d)(const char*)=getdate;\nint *err=&getdate_err;\nint (*p)(struct timeb*)=ftime;\n' |
            "$compiler" -std="$std" -D_XOPEN_SOURCE=700 -nostdinc -isystem "$inc" -fsyntax-only -Wall -Wextra -Werror -x "$lang" -
    done
done
echo 'getdate/ftime: 27 private locale/template rows, all pinned errors, copy-relocated error identity, 64 realtime and 64 injected ms samples, static and same owned PIE'
