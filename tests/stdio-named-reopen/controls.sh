#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname "$0")" && pwd)
source "$here/../../tools/env.sh"
candidate=$(realpath "${1:?compiled candidate target}")
prior=
if (( $#==2 )); then prior=$(realpath "$2"); fi
test "$#" -le 2
w=$(mktemp -d); trap 'rm -rf -- "$w"' EXIT
cd "$w"
"$MUSL_PREFIX/bin/musl-gcc" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fno-pie -c "$here/controls.c" -o common.o
run() {
    local tag=$1 core=$2
    ld -static -z noexecstack --wrap=lseek -Map "$tag.map" -o "$tag" "$core/crt1.o" common.o "$core/libvelc.a"
    grep -F "$core/libvelc.a(stdio.o)" "$tag.map" >/dev/null
    timeout --kill-after=1s 8s env -i LC_ALL=C "./$tag" >"$tag.out" 2>"$tag.err" || { cat "$tag.err" >&2;return 1; }
    test ! -s "$tag.err"
}
run candidate "$candidate"
if [[ -n "$prior" ]]; then
    run prior "$prior"
    cmp candidate.out prior.out
fi
printf '%s\n' 'seekable named: success errno=61' 'injected EIO named: failure errno=5 old_fd=closed' 'cookie ESPIPE named: failure errno=29 close=1' 'memory named: failure errno=9' | cmp - candidate.out
cat candidate.out
echo 'PASS named reopen: seekable and EIO, cookie, memory controls remain unchanged'
