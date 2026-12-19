#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
core=$(realpath "$1"); cc="$MUSL_PREFIX/bin/musl-gcc"; d=$(mktemp -d)
trap 'rm -rf -- "$d"' EXIT
mkdir "$d/other"
"$cc" -std=c11 -O2 -fPIC -c tests/start-needed/main.c -o "$d/main.o"
"$cc" -std=c11 -O2 -fPIC -c tests/start-needed/leaf.c -o "$d/leaf.o"
for mode in duplicate alternate-init;do
    mkdir "$d/$mode"
    flag=-DVELC_FIXTURE_DUPLICATE; ldflags=()
    if [[ $mode != duplicate ]]; then
        flag=-DVELC_FIXTURE_ALTERNATE_INIT
        ldflags=(-Wl,-init,leaf_alternate_init)
    fi
    "$cc" -std=c11 -O2 -fPIC -fno-builtin -Wall -Wextra -Werror "$flag" -c tests/start-needed/lifecycle-boundary.c -o "$d/$mode-extra.o"
    "$cc" -shared -Wl,--hash-style=gnu,-soname,libleaf.so,-z,now,-z,relro "${ldflags[@]}" "$d/leaf.o" "$d/$mode-extra.o" -o "$d/$mode/libleaf.so"
    "$cc" -fPIC -pie -Wl,--export-dynamic,-z,now,-z,relro,"--dynamic-linker,$d/provider" '-Wl,-rpath,$ORIGIN' "$d/main.o" -L"$d/$mode" -Wl,--no-as-needed,-l:libleaf.so -o "$d/$mode/app"
done
python3 - "$d" "$core/libc.so" <<'PY'
from pathlib import Path
import re,subprocess,sys
d,lib=map(Path,sys.argv[1:])
def lines(path,*a): return subprocess.check_output(['readelf',*a,str(path)],text=True)
def defn(path,name,binding):
 hits=[x.split() for x in lines(path,'--dyn-syms','-W').splitlines() if len(x.split())>=8 and x.split()[7]==name]
 assert len(hits)==1 and hits[0][3:6]==['FUNC',binding,'DEFAULT'] and hits[0][6].isdigit(),(path,name,hits)
 return int(hits[0][1],16)
def tag(path,name):
 hits=re.findall(r'\('+name+r'\)\s+(0x[0-9a-f]+)',lines(path,'-dW'))
 assert len(hits)==1
 return int(hits[0],16)
for n in ('init','fini'):
 assert defn(lib,'_'+n,'WEAK')==tag(lib,n.upper())!=0
first=d/'duplicate/libleaf.so'
alternate=d/'alternate-init/libleaf.so'
assert defn(first,'_init','GLOBAL')==tag(first,'INIT')!=0
assert defn(first,'abs','GLOBAL')!=0 and defn(lib,'abs','GLOBAL')!=0
assert defn(alternate,'_init','GLOBAL')!=tag(alternate,'INIT')!=0
assert defn(alternate,'_fini','GLOBAL')==tag(alternate,'FINI')!=0
PY
for mode in duplicate alternate-init;do
    fixture="$d/$mode/app"; leaf="$d/$mode/libleaf.so"
    initial=$(sha256sum "$fixture")
    for owner in pinned native;do
        so="$MUSL_SO";[[ $owner = pinned ]]||so="$core/libc.so"
        ln -sfn "$(realpath "$so")" "$d/provider"
        rc=0
        (cd "$d/other";timeout 8 env -i LC_ALL=C "$fixture" "$leaf") >"$d/$owner.out" 2>"$d/$owner.err"||rc=$?
        [[ ! -s "$d/$owner.err" && $(sha256sum "$fixture") == "$initial" ]]
        if [[ $owner = pinned ]];then
            [[ $rc = 0 && $(cat "$d/$owner.out") = lamAL ]]
        else
            [[ $rc = 127 && ! -s "$d/$owner.out" ]]
        fi
    done
done
echo 'PASS startup lifecycle boundary: actual duplicate abs and hook/DT_INIT mismatch refused before constructors'
