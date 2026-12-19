#!/usr/bin/env bash
set -euo pipefail
if [[ $# != 6 ]]; then
    echo "usage: $0 BASELINE_CORE CANDIDATE_CORE MUSL_PREFIX GLIBC_CC CPU OUTPUT_JSONL" >&2
    exit 2
fi
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
old=$(realpath -- "$1"); new=$(realpath -- "$2"); musl=$(realpath -- "$3")
gcc=$(command -v -- "$4"); gcc=$(realpath -- "$gcc")
cpu=$5; output=$(realpath -m -- "$6")
out=$(mktemp -d); trap 'rm -rf -- "$out"' EXIT
export LC_ALL=C
unset CPATH C_INCLUDE_PATH CPLUS_INCLUDE_PATH LIBRARY_PATH LD_PRELOAD LD_LIBRARY_PATH
cd "$out"
# Compile exactly once. Generic public ABI only: do not introduce a second
# musl-header C object while comparing runtimes. Default C11 glibc headers.
"$gcc" -std=c11 -O2 -fno-builtin -c "$here/matrix.c" -o matrix.o
ld -static -o old "$old/crt1.o" matrix.o "$old/libvelc.a"
ld -static -o aa "$old/crt1.o" matrix.o "$old/libvelc.a"
cmp old aa
ld -static -o new "$new/crt1.o" matrix.o "$new/libvelc.a"
"$musl/bin/musl-gcc" -static matrix.o -o musl
"$gcc" matrix.o -o glibc
sha256sum matrix.o "$old/libvelc.a" "$new/libvelc.a" "$musl/lib/libc.a" >&2
"$gcc" --version | sed -n '1p' >&2
getconf GNU_LIBC_VERSION >&2
awk '/model name/ { sub(/^[^:]+: */,"");print;exit }' /proc/cpuinfo >&2
python3 "$here/run.py" "$cpu" "$output" "${ROUNDS:-9}"
