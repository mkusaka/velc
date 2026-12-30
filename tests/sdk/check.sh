#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
out=target/tests/sdk
mkdir -p "$out"
unset VELC_OUT VELC_INCLUDE VELC_CC CPATH C_INCLUDE_PATH CPLUS_INCLUDE_PATH OBJC_INCLUDE_PATH
bash tests/sdk/header-list.sh "$MUSL_PREFIX/include" abi/musl/include
python3 tests/sdk/abi.py abi/musl/include "$MUSL_PREFIX/include" abi/musl/static.txt "$out"
python3 tests/sdk/required-constants-negative.py abi/musl/include "$MUSL_PREFIX/include"
LC_ALL=C python3 tests/sdk/s92-scope-negative.py
python3 tests/sdk/s92-elf-only.py "$MUSL_PREFIX/lib/libc.a" "$MUSL_SO" \
    "$ROOT/target/velc/libvelc.a" "$ROOT/target/velc/libc.so"

python3 - "$MUSL_SO" "$ROOT/target/velc/libc.so" <<'EOP'
from pathlib import Path
import re,sys,subprocess
sys.path.insert(0,str(Path("tests/sdk").resolve()))
from abi import WIDE_ALIASES, WIDE_SCAN_FRONTENDS
for lib in sys.argv[1:]:
    rows={}
    for line in subprocess.check_output(["readelf","--dyn-syms","--wide",lib],text=True).splitlines():
        f=line.split()
        if len(f)>=8 and f[0].endswith(":") and f[0][:-1].isdigit():rows[f[7]]=f
    for name in ("scanf","fscanf","sscanf","vscanf","vfscanf","vsscanf")+WIDE_SCAN_FRONTENDS:
        target,alias=rows[name],rows["__isoc99_"+name]
        assert target[1]==alias[1] and target[3:6]==["FUNC","GLOBAL","DEFAULT"] and alias[3:6]==["FUNC","WEAK","DEFAULT"],name
    for core,aliases in (("__fgetwc_unlocked",("fgetwc_unlocked","getwc_unlocked")),("__fputwc_unlocked",("fputwc_unlocked","putwc_unlocked"))):
        strong=rows[core]; assert strong[3:6]==["FUNC","GLOBAL","DEFAULT"]
        for alias in aliases:
            weak=rows[alias]; assert weak[3:6]==["FUNC","WEAK","DEFAULT"] and weak[1]==strong[1],alias
    for name in sorted(WIDE_ALIASES):
        strong,weak=rows["__"+name],rows[name]
        assert strong[1]==weak[1] and strong[3:6]==["FUNC","GLOBAL","DEFAULT"] and weak[3:6]==["FUNC","WEAK","DEFAULT"],name
print("PASS input SDK: twelve non-header weak __isoc99 aliases identify each real public scanning implementation")
print("PASS wide locale SDK: 20 public typed names and 20 strong native aliases with matching addresses in each ELF")
EOP

musl="$MUSL_PREFIX/bin/musl-gcc"
flags=(-O2 -Wall -Wextra -Werror -fno-builtin -fno-pie -fstack-protector-all)
input=tests/sdk/demo.c
# Hermetic declarations: even malicious global header paths may not change the build.
mkdir -p "$out/poison"
echo '#error host environment leaked into this build' >"$out/poison/stdio.h"
CPATH="$out/poison" C_INCLUDE_PATH="$out/poison" \
    tools/velc-cc -std=c11 "${flags[@]}" -MD -MF "$out/sdk.d" -c "$input" -o "$out/demo.o"
if grep -E '(/usr/(local/)?include|/gcc/|musl-prefix|/poison)/' "$out/sdk.d"; then
    echo "non-SDK header appeared in candidate" >&2; exit 1
fi
grep -Fq '/abi/musl/include/stdio.h' "$out/sdk.d"
tools/velc-cc "$out/demo.o" -Wl,-Map,"$out/candidate.map" -o "$out/candidate"
tools/velc-cc -std=c11 "${flags[@]}" "$input" -o "$out/single"
"$musl" -std=c11 "${flags[@]}" -static -no-pie "$input" -o "$out/reference"
"$out/reference" >"$out/reference.txt"
for source in candidate single; do
    test -z "$(nm -u "$out/$source")"
    if readelf -lW "$out/$source" | grep -E 'INTERP|DYNAMIC'; then exit 1; fi
    readelf -h "$out/$source" | grep -Eq 'Type:.*EXEC'
    "$out/$source" >"$out/$source.txt"
    cmp "$out/reference.txt" "$out/$source.txt"
done
grep -Fq "$ROOT/target/velc/libvelc.a(velc_c-pthread_rwlock_destroy.o)" "$out/candidate.map"
for obj in velc runtime velc_alloc stdio posix dirfd net; do
    grep -Fq "$ROOT/target/velc/libvelc.a($obj-" "$out/candidate.map"
done
if grep -E '/(libc\.a|libc\.so|libgcc|crtbegin|crtend|crti\.o|crtn\.o)' "$out/candidate.map"; then
    echo 'unexpected compiler-supplied runtime object' >&2; exit 1
fi
if tools/velc-cc -pie "$out/demo.o" -o "$out/invalid" >"$out/reject.txt" 2>&1; then
    echo "accepted unsupported dynamic profile" >&2; exit 1
fi
grep -Fq 'unsupported for the native' "$out/reject.txt"
# The candidate headers must compile the original test clients independently.
for file in tests/{alloc,stdio,streams,intparse,signal,linux,sync,getopt,ctype,sort,dirfd,posix,integer,net,env,sigmask,paths,dirlife,timing,buffer,unlocked}/smoke.c \
            tests/dirfd/guard.c crates/velc-rt/src/{smoke,image,exit_hooks}.c; do
    tools/velc-cc -std=gnu11 -DWITH_TLS=1 "${flags[@]}" -fsyntax-only "$file"
done
printf 'PASS SDK driver: no host headers, CRT, libgcc or libc; single and split builds match musl\n'
bash tests/sdk/atomics.sh "$ROOT/target/velc" "$MUSL_PREFIX"

# The exact selected reference probe, now compiled against *only* the
# project's headers and linked to three independent candidate profiles.
test "$(wc -l <abi/musl/layout-x86_64.tsv)" = 218
for profile in exec pie dynamic; do
    mode=()
    case "$profile" in
        pie) mode=(-static-pie) ;;
        dynamic) mode=(--velc-dynamic) ;;
    esac
    exe="$out/layout-$profile"
    tools/velc-cc "${mode[@]}" -std=c11 -O2 -Wall -Wextra -Werror -MD -MF "$exe.d" abi/tools/layout_probe.c -o "$exe"
    if grep -E '(/usr/(local/)?include|/gcc/|musl-prefix|/poison)/' "$exe.d"; then exit 1; fi
    grep -Fq '/abi/musl/include/pthread.h' "$exe.d"
    readelf -lWd "$exe" >"$exe.elf"
    if [[ $profile == dynamic ]]; then
        grep -Fq "Requesting program interpreter: $ROOT/target/velc/libc.so]" "$exe.elf"
        test "$(grep -c '(NEEDED)' "$exe.elf")" = 1
        grep -Fq 'Shared library: [libc.so]' "$exe.elf"
    else
        if grep -E 'INTERP|NEEDED' "$exe.elf"; then exit 1; fi
        test -z "$(nm -u "$exe")"
    fi
    timeout 5 "$exe" >"$exe.tsv"
    cmp abi/musl/layout-x86_64.tsv "$exe.tsv"
done
ar p "$MUSL_PREFIX/lib/libc.a" pty.lo > "$out/ptsname-reference.o"
python3 - "$out/ptsname-reference.o" "$ROOT/target/velc/termios.o" <<'PYV'
import subprocess,sys
for p in sys.argv[1:]:
 t=[s.split() for s in subprocess.check_output(["readelf","-sW",p],text=True).splitlines()]
 a,b=[next(x for x in t if len(x)==8 and x[-1]==n) for n in ("__ptsname_r","ptsname_r")]
 assert a[3:6]==["FUNC","GLOBAL","HIDDEN"] and b[3:6]==["FUNC","WEAK","DEFAULT"] and (a[1],a[2],a[6])==(b[1],b[2],b[6])
print("PASS private ptsname implementation: hidden archive entry and weak public alias, each same address")
PYV
echo 'PASS SDK live layout: 218 records on ET_EXEC, static PIE and owned-interpreter PIE'
