#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd); source "$root/tools/env.sh"; cd "$root"
core=$(realpath "${1:-target/velc}"); m="$MUSL_PREFIX/lib"; t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
cc="$MUSL_PREFIX/bin/musl-gcc"
"$cc" -std=c11 -O2 -fPIC -fno-builtin -Wall -Wextra -Werror -c tests/musl-crt/weak-hooks.c -o "$t/main.o"
"$cc" -c tests/musl-crt/section-hooks.S -o "$t/fragment.o"
for who in musl velc; do
    if [[ $who == musl ]];then dir="$m";lib="$m/libc.a"; else dir="$core";lib="$core/libvelc.a";fi
    dso="$dir/libc.so"
    for assembly in bare fragments;do
        before=();after=()
        if [[ $assembly == fragments ]];then before=("$m/crti.o" "$t/fragment.o");after=("$m/crtn.o");fi
        ld -static -z noexecstack -o "$t/$who.$assembly.static" "$m/crt1.o" "${before[@]}" "$t/main.o" "$lib" "${after[@]}"
        ld -pie -z now -z noexecstack --dynamic-linker "$dso" -o "$t/$who.$assembly.pie" "$m/Scrt1.o" "${before[@]}" "$t/main.o" -L"$dir" -l:libc.so "${after[@]}"
        for mode in static pie;do
            rc=0; env -i LC_ALL=C timeout 8 "$t/$who.$assembly.$mode" "$assembly" >"$t/out" || rc=$?
            test "$rc" = 23; if [[ $assembly == bare ]];then printf CMAD >"$t/expected";else printf ICMADF >"$t/expected";fi
            cmp "$t/expected" "$t/out"
        done
    done
    readelf --dyn-syms -W "$dso" |awk '$8=="_init" || $8=="_fini" { if($4!="FUNC" || $5!="WEAK" || $6!="DEFAULT" || $7=="UND") exit 1; a[$8]=$2; } END {if(length(a)!=2 || a["_init"]==a["_fini"]) exit 1}'
    # Explicitly compare only the two selected weak archive definitions, not unrelated local labels.
    nm --defined-only "$lib" 2>/dev/null |awk '$2=="W" && ($3=="_init" || $3=="_fini") {a[$3]++} END {if(a["_init"]!=1 || a["_fini"]!=1)exit 1}'
done
echo 'PASS ordinary CRT weak hooks: static and owned/pinned PIE, default identity/errno and real crti/crtn fragment order'
