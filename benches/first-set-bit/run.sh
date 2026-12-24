#!/usr/bin/env bash
set -euo pipefail
if [[ $# != 6 ]]; then
    echo "usage: $0 BASELINE_CORE VERIFIED_VELC_OBJECT MUSL_PREFIX GLIBC_CC CPU OUTPUT_JSONL" >&2
    exit 2
fi
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
old=$(realpath "$1"); obj=$(realpath "$2"); musl=$(realpath "$3")
gcc=$(command -v -- "$4"); gcc=$(realpath -- "$gcc")
cpu=$5; dest=$(realpath -m -- "$6")
export LC_ALL=C
unset CPATH C_INCLUDE_PATH CPLUS_INCLUDE_PATH LIBRARY_PATH LD_PRELOAD LD_LIBRARY_PATH
out=$(mktemp -d); trap 'rm -rf -- "$out"' EXIT
cd "$out"
"$gcc" -std=c11 -O2 -fno-builtin -Wall -Wextra -Werror -c "$here/matrix.c" -o pair.o
ar p "$old/libvelc.a" velc.o >base-velc.o
test -s base-velc.o
cp "$old/libvelc.a" new.a
cp "$obj" velc.o
ar rD new.a velc.o
for x in old aa; do ld -static -z noexecstack -o "$x" "$old/crt1.o" pair.o "$old/libvelc.a"; done
cmp old aa
ld -static -z noexecstack -o new "$old/crt1.o" pair.o new.a
"$musl/bin/musl-gcc" -static pair.o -o musl
"$gcc" pair.o -o glibc
sha256sum pair.o base-velc.o velc.o "$old/libvelc.a" new.a "$musl/lib/libc.a" >&2
"$gcc" --version | sed -n '1p' >&2
ld --version | sed -n '1p' >&2
getconf GNU_LIBC_VERSION >&2
awk '/model name/ { sub(/^[^:]+: */,"");print;exit }' /proc/cpuinfo >&2
python3 "$here/run.py" "$cpu" "$dest" "${ROUNDS:-13}"
