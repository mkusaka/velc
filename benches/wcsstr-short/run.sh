#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
old=$(realpath "${1:?baseline core}")
obj=$(realpath "${2:?candidate velc.o}")
musl=$(realpath "${3:?pinned musl prefix}")
cc=${4:?glibc compiler}
cpu=${5:?CPU}
json=$(realpath -m "${6:?new output JSONL}")
out=$(mktemp -d); trap 'rm -rf -- "$out"' EXIT
export LC_ALL=C
unset CPATH C_INCLUDE_PATH CPLUS_INCLUDE_PATH LIBRARY_PATH LD_PRELOAD LD_LIBRARY_PATH
cd "$out"
"$cc" -std=c11 -O2 -fno-builtin -Wall -Wextra -Werror -c "$here/matrix.c" -o pair.o
for x in old aa; do ld -static -z noexecstack -o "$x" "$old/crt1.o" pair.o "$old/libvelc.a";done
cmp old aa
cp "$old/libvelc-units.a" new.a; cp "$obj" velc.o; ar rD new.a velc.o
ld -static -z noexecstack -o new "$old/crt1.o" pair.o new.a
"$musl/bin/musl-gcc" -static pair.o -o musl
"$cc" pair.o -o glibc
sha256sum pair.o "$old/libvelc.a" velc.o new.a "$musl/lib/libc.a" >&2
python3 "$here/run.py" "$cpu" "$json" "${ROUNDS:-13}"
