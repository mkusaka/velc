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
bash "$sdk" --velc-dynamic -std=c11 -O2 -Wall -Wextra -Werror -c "$here/query.c" -o pair.o
"$musl/bin/musl-gcc" -static -no-pie pair.o -o ref
bash "$sdk" -Wl,-Map=own.map pair.o -o own
bash "$sdk" --velc-dynamic pair.o -o dyn
test -z "$(nm -u own)"
grep -F 'libvelc.a(identity.o)' own.map >/dev/null
readelf -lW dyn | grep -F "Requesting program interpreter: $core/libc.so]" >/dev/null
for k in ref own dyn; do timeout 8 env -i LC_ALL=C "./$k" >"$k.out"; done
cmp ref.out own.out; cmp ref.out dyn.out
test "$(cat ref.out)" = "native credential snapshot size, alias, errno and canaries passed"

cat >visibility.h <<'C'
#include <unistd.h>
int (*u)(uid_t *, uid_t *, uid_t *)=getresuid;
int (*g)(gid_t *, gid_t *, gid_t *)=getresgid;
C
cat >posix.h <<'C'
#include <unistd.h>
uid_t (*u)(void)=getuid;
gid_t (*g)(void)=getgid;
C
for language in c c++; do
    std=c11; cc=cc
    if [[ $language == c++ ]]; then std=c++17; cc=c++; fi
    VELC_CC=$cc bash "$sdk" -x "$language" -std="$std" -U_GNU_SOURCE -D_GNU_SOURCE -Werror -fsyntax-only visibility.h
    for profile in _POSIX_C_SOURCE=200809L _XOPEN_SOURCE=700 _BSD_SOURCE; do
        VELC_CC=$cc bash "$sdk" -x "$language" -std="$std" -U_GNU_SOURCE -D"$profile" -Werror -fsyntax-only posix.h
        if VELC_CC=$cc bash "$sdk" -x "$language" -std="$std" -U_GNU_SOURCE -D"$profile" -Werror -fsyntax-only visibility.h >absent.log 2>&1; then exit 1; fi
        grep -q getresuid absent.log
        grep -q getresgid absent.log
    done
done
ar p "$core/libvelc.a" identity.o >identity.o
for file in identity.o "$core/libc.so" "$musl/lib/libc.so"; do
    flags=-Ws; if [[ $file == *.so ]]; then flags=--dyn-syms; fi
    for symbol in getresuid getresgid; do
        readelf -W "$flags" "$file" | awk -v s="$symbol" '$8==s&&$4=="FUNC"&&$5=="GLOBAL"&&$6=="DEFAULT"&&$7!="UND"{n++} END{exit n!=1}'
    done
done
echo 'PASS getresuid/getresgid: native read-only snapshots, GNU-only SDK and same-C-object pinned/ELF compatibility'
