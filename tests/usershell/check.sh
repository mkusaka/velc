#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(cd -- "$here/../.." && pwd)
core=$(realpath "${1:?velc artifacts}")
musl=$(realpath "${2:?pinned musl prefix}")
out=$(mktemp -d); trap 'rm -rf -- "$out"' EXIT
export VELC_OUT="$core"
sdk="$root/tools/velc-cc"
cd "$out"
wrap=(-Wl,--wrap=fopen,--wrap=fmemopen,--wrap=fclose,--wrap=getline)
bash "$sdk" --velc-dynamic -std=c11 -Wall -Wextra -Werror -O2 -c "$here/fixture.c" -o pair.o
"$musl/bin/musl-gcc" -static -no-pie "${wrap[@]}" pair.o -o ref
bash "$sdk" "${wrap[@]}" -Wl,-Map=own.map pair.o -o own
bash "$sdk" -static-pie "${wrap[@]}" pair.o -o pie
grep -F 'libvelc.a(accounts.o)' own.map >/dev/null
test -z "$(nm -u own)"
test -z "$(nm -u pie)"
for k in ref own pie; do timeout 10 env -i LC_ALL=C "./$k" >"$k.out"; done
cmp ref.out own.out; cmp ref.out pie.out
test "$(cat ref.out)" = "native synthetic shell iterator cursor, extent, fallback and allocation reuse passed"

cat >visible.h <<'C'
#include <unistd.h>
char *(*g)(void)=getusershell;
void (*s)(void)=setusershell;
void (*e)(void)=endusershell;
C
for language in c c++; do
    std=c11; cc=cc
    if [[ $language == c++ ]]; then std=c++17; cc=c++; fi
    for profile in _GNU_SOURCE _BSD_SOURCE; do
        VELC_CC=$cc bash "$sdk" -x "$language" -std="$std" -U_GNU_SOURCE -D"$profile" -Werror -fsyntax-only visible.h
    done
    for profile in _POSIX_C_SOURCE=200809L _XOPEN_SOURCE=700; do
        if VELC_CC=$cc bash "$sdk" -x "$language" -std="$std" -U_GNU_SOURCE -D"$profile" -Werror -fsyntax-only visible.h >absent.log 2>&1; then exit 1; fi
        for name in getusershell setusershell endusershell; do grep -q "$name" absent.log; done
    done
done
ar p "$core/libvelc.a" accounts.o >accounts.o
for file in accounts.o "$core/libc.so" "$musl/lib/libc.so"; do
    flags=-Ws; if [[ $file == *.so ]]; then flags=--dyn-syms; fi
    for symbol in getusershell setusershell endusershell; do
        readelf -W "$flags" "$file" | awk -v s="$symbol" '$8==s&&$4=="FUNC"&&$5=="GLOBAL"&&$6=="DEFAULT"&&$7!="UND"{n++} END{exit n!=1}'
    done
done
echo 'PASS synthetic usershell (reference and native ET_EXEC/static PIE only), GNU/BSD SDK and dynamic ELF metadata'
