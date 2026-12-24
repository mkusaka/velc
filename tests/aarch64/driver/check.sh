#!/usr/bin/env bash
# The compiler driver of an installed AArch64 prefix, in every link mode.
# usage: check.sh PREFIX
set -euo pipefail
prefix=$(realpath -- "$1")
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
d=$(mktemp -d)
trap 'rm -rf -- "$d"' EXIT
cc=$prefix/bin/velc-cc
loader=$prefix/lib/libc.so
warn=(-std=c11 -O2 -Wall -Wextra -Werror)
cd "$d"
fail() { echo "FAIL: $*" >&2; exit 1; }
rejects() { if "$@" >/dev/null 2>&1; then fail "accepted: $*"; fi; }

"$cc" "${warn[@]}" -shared -Wl,-soname,libpart.so "$here/part.c" -o libpart.so
"$cc" "${warn[@]}" -static -DSTATIC "$here/main.c" "$here/part.c" -lm -lpthread -o static
"$cc" "${warn[@]}" -static-pie -DSTATIC "$here/main.c" "$here/part.c" -o static-pie
"$cc" "${warn[@]}" -dynamic "$here/main.c" -L. -lpart -Wl,-rpath,"$d" -lm -lpthread -ldl -o dynamic
VELC_INTERPRETER=$loader "$cc" "${warn[@]}" -pie "$here/main.c" ./libpart.so -Wl,-rpath,"$d" -o pie
# Separate compilation and linking.
"$cc" "${warn[@]}" -dynamic -c "$here/main.c" -o main.o
"$cc" -dynamic main.o -L. -lpart -Wl,-rpath,"$d" -o relinked
# An argument must reach the program, and the interpreter also runs directly.
for p in static static-pie dynamic pie relinked; do
    [[ $("./$p" x) == "part=42 tls=7 argc=2 at=1" ]] || fail "$p"
done
[[ $("$loader" ./dynamic x) == "part=42 tls=7 argc=2 at=1" ]] || fail interpreter

needed() { readelf -dW "$1" | sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p' | sort | tr '\n' ' '; }
[[ $(needed dynamic) == "libc.so libpart.so " ]] || fail "NEEDED: $(needed dynamic)"
[[ $(needed libpart.so) == "libc.so " ]] || fail "NEEDED: $(needed libpart.so)"
[[ -z $(needed static) && -z $(needed static-pie) ]] || fail "static program has NEEDED"
readelf -lW dynamic | grep -qF "interpreter: $loader]" || fail "interpreter path"
for p in static static-pie libpart.so; do
    if readelf -lW "$p" | grep -q INTERP; then fail "$p has an interpreter"; fi
done
readelf -hW static | grep -q 'Type: *EXEC' || fail "static type"
for p in static-pie dynamic libpart.so; do
    readelf -hW "$p" | grep -q 'Type: *DYN' || fail "$p type"
done
for p in static static-pie dynamic libpart.so; do
    readelf -hW "$p" | grep -q 'Machine: *AArch64' || fail "$p machine"
    if readelf -lW "$p" | grep -Eq 'GNU_STACK.*E'; then fail "$p: executable stack"; fi
    if readelf -dW "$p" | grep -q TEXTREL; then fail "$p: text relocation"; fi
done

# C++ without a C++ library.
if command -v g++ >/dev/null; then
    printf '#include <stdio.h>\nstruct S { S() { puts("made"); } } s;\nint main() { return 0; }\n' > c.cc
    for mode in -static -static-pie -dynamic; do
        VELC_CC=g++ "$cc" $mode -fno-exceptions -fno-rtti c.cc -o cxx
        [[ $(./cxx) == made ]] || fail "C++ $mode"
    done
fi

# Host libraries, conflicting modes and options that bypass the prefix.
printf 'int main(void) { return 0; }\n' > e.c
"$cc" e.c -o e
rejects "$cc" e.c -lz-not-here -o e
rejects "$cc" -dynamic e.c -lgcc_s -o e
rejects "$cc" -static -dynamic e.c -o e
rejects "$cc" -shared -static-pie e.c -o e
rejects "$cc" -nostdlib e.c -o e
rejects "$cc" -m32 e.c -o e
printf '#include <gnu/libc-version.h>\n' > h.c
rejects "$cc" -c h.c -o h.o
echo "driver: 5 link modes, C++, and 7 rejections"
