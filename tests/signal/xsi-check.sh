#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(cd -- "$here/../.." && pwd)
core=$(realpath "${1:?velc artifacts}")
musl=$(realpath "${2:?musl prefix}")
out=$(mktemp -d); trap 'rm -rf -- "$out"' EXIT
export VELC_OUT=$core
sdk="$root/tools/velc-cc"
cd "$out"
bash "$sdk" --velc-dynamic -std=c11 -Wall -Wextra -Werror -O2 -c "$here/xsi.c" -o pair.o
"$musl/bin/musl-gcc" -static -no-pie pair.o -o ref
bash "$sdk" -Wl,-Map=own.map pair.o -o own
bash "$sdk" --velc-dynamic pair.o -o dyn
test -z "$(nm -u own)"
grep -F 'libvelc.a(signal.o)' own.map >/dev/null
readelf -lW dyn | grep -F "Requesting program interpreter: $core/libc.so]" >/dev/null
for k in ref own dyn; do timeout 8 env -i LC_ALL=C "./$k" >"$k.out"; done
cmp ref.out own.out; cmp ref.out dyn.out
test "$(cat ref.out)" = "XSI signal mask/action/pending semantics passed"
cat >visible.h <<'C'
#include <signal.h>
static int (*p[5])(int) = {sighold,sigignore,sigpause,sigrelse,0};
static int (*q)(int,int)=siginterrupt;
static void (*(*r)(int,void (*)(int)))(int)=sigset;
int f(void){ return p[0]==0 || q==0 || r==0 || SIG_HOLD==SIG_IGN; }
C
for lang in c c++; do
    std=c11; cc=cc
    if [[ $lang == c++ ]]; then std=c++17; cc=c++; fi
    for profile in _XOPEN_SOURCE _GNU_SOURCE _BSD_SOURCE; do
        VELC_CC=$cc bash "$sdk" -x "$lang" -std="$std" -U_GNU_SOURCE -D"$profile"=700 -Werror -fsyntax-only visible.h
    done
    printf '#include <signal.h>\nvoid g(void){(void)SIG_HOLD;}\n' >posix.h
    VELC_CC=$cc bash "$sdk" -x "$lang" -std="$std" -U_GNU_SOURCE -D_POSIX_C_SOURCE=200809L -Werror -fsyntax-only posix.h
    if VELC_CC=$cc bash "$sdk" -x "$lang" -std="$std" -U_GNU_SOURCE -D_POSIX_C_SOURCE=200809L -Werror -fsyntax-only visible.h >absent.log 2>&1; then exit 1; fi
    grep -q sighold absent.log
    if VELC_CC=$cc bash "$sdk" -x "$lang" -std="$std" -U_GNU_SOURCE -Werror -fsyntax-only posix.h >absent.log 2>&1; then exit 1; fi
    grep -q SIG_HOLD absent.log
done
ar p "$core/libvelc.a" signal.o >signal.o
for artifact in signal.o "$core/libc.so" "$musl/lib/libc.so"; do
    flags=-Ws
    if [[ $artifact == *.so ]]; then flags=--dyn-syms; fi
    for symbol in sighold sigignore siginterrupt sigpause sigrelse sigset; do
        readelf -W "$flags" "$artifact" | awk -v s="$symbol" '$8==s&&$4=="FUNC"&&$5=="GLOBAL"&&$6=="DEFAULT"&&$7!="UND"{n++} END{exit n!=1}'
    done
done
echo 'PASS XSI signal legacy wrappers: pinned same object, real pending/restore, C/C++ profile visibility and strong ELF definitions'
