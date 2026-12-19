#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
core=$(realpath "$1"); musl=$(realpath "$2"); m="$musl/lib"
out=$(mktemp -d);trap 'rm -rf "$out"' EXIT
cd "$out"
cc -nostdinc -isystem "$root/abi/musl/include" -std=c11 -O2 -Wall -Wextra -Werror -fPIE -c "$root/tests/host-error/fixture.c" -o pair.o
ld -static -z noexecstack -o ref "$m/crt1.o" pair.o "$m/libc.a"
ld -static -z noexecstack -o own "$core/crt1.o" pair.o "$core/libvelc.a"
ld -pie -z noexecstack --dynamic-linker "$core/libc.so" -o dyn "$core/Scrt1.o" pair.o -L"$core" -lc
readelf -Wr dyn | grep -E 'R_X86_64_COPY .* h_errno [+] 0$' >/dev/null
for p in ref own dyn;do timeout 10 env -i LC_ALL=C "./$p" >"$p.out" 2>"$p.err";done
timeout 10 env -i LC_ALL=C "$m/libc.so" ./dyn >pinned.out 2>pinned.err
test "$(wc -l <ref.out)" = 14
test "$(wc -l <ref.err)" = 7
for p in own dyn pinned;do cmp ref.out "$p.out"; cmp <(sort ref.err) <(sort "$p.err");done
for provider in "$core/libc.so" "$m/libc.so";do
    readelf --dyn-syms -W "$provider" | awk '
        $4=="FUNC" && $5=="GLOBAL" && $6=="DEFAULT" && ($8=="__h_errno_location"||$8=="herror"||$8=="hstrerror"){a++}
        $3==4 && $4=="OBJECT" && $5=="GLOBAL" && $6=="DEFAULT" && $8=="h_errno"{b++}
        END {exit a!=3 || b!=1}'
done
for inc in "$root/abi/musl/include" "$musl/include";do
    for lang in c c++;do
        compiler=cc; std=c11; [[ $lang == c ]] || { compiler=c++;std=c++17; }
        printf '#include <netdb.h>\nint *f(void){return &h_errno;}\nvoid (*p)(const char *)=herror;\n' |
            "$compiler" -std="$std" -D_GNU_SOURCE -nostdinc -isystem "$inc" -fsyntax-only -Wall -Wextra -Werror -x "$lang" -
        printf '#include <netdb.h>\n#ifdef h_errno\n#error h_errno must not be visible\n#endif\n' |
            "$compiler" -std="$std" -U_GNU_SOURCE -D_POSIX_C_SOURCE=200809L -nostdinc -isystem "$inc" -fsyntax-only -Wall -Wextra -Werror -x "$lang" -
    done
done
echo 'PASS native h_errno object/copy, worker/default and custom-stack isolation, diagnostics and feature gating'
