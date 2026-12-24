#!/usr/bin/env bash
set -euo pipefail
ulimit -c 0
here=$(cd -- "$(dirname -- "$0")" && pwd)
source "$here/../../tools/env.sh"
core=$(realpath "${1:?core}")
ref="$MUSL_PREFIX/lib/libc.so"
candidate="$core/libc.so"
test "$#" -le 2
if [[ $# == 2 ]]; then
    w=$(realpath "$2")
    test -d "$w" && test -z "$(ls -A -- "$w")"
else
    w=$(mktemp -d); trap 'rm -rf -- "$w"' EXIT
fi
musl="$MUSL_PREFIX/bin/musl-gcc"
"$musl" -std=c11 -O2 -fPIC -fno-builtin -Wall -Wextra -Werror -c "$here/numeric.c" -o "$w/same.o"
"$musl" -pie -Wl,--hash-style=both,-z,now,-z,relro "-Wl,--dynamic-linker,$w/provider" "$w/same.o" -o "$w/test"
readelf -Wd "$w/test" > "$w/needed"
grep -Fq 'Shared library: [libc.so]' "$w/needed"
test "$(grep -c '(NEEDED)' "$w/needed")" = 1
readelf -Wr "$w/test" | awk '/gethostbyname2?_r/{found[$5]=1} END{exit !(found["gethostbyname_r"] && found["gethostbyname2_r"])}'
sha256sum "$w/test" "$w/same.o" "$ref" "$candidate" > "$w/before.sha"
for mode in ref candidate; do
    provider=${!mode}
    ln -sfnT "$provider" "$w/provider"
    test "$(realpath "$w/provider")" = "$(realpath "$provider")"
    env -i LC_ALL=C timeout --kill-after=1s 10s "$w/test" "$provider" "$mode" > "$w/$mode.out" 2> "$w/$mode.err"
    test ! -s "$w/$mode.err"
    : > "$w/owned-file"
    python3 - "$w" "$mode" <<'CONTROL'
from pathlib import Path
import os, signal, subprocess, sys
directory, mode = Path(sys.argv[1]), sys.argv[2]
res = subprocess.run([directory / "test", directory / "owned-file", "guard"],
                     env={"LC_ALL": "C"}, stdout=subprocess.PIPE,
                     stderr=subprocess.PIPE, timeout=10)
(directory / (mode + ".guard.exit")).write_text(str(res.returncode) + "\n")
assert res.returncode == -signal.SIGSYS and not res.stdout and not res.stderr
CONTROL
    printf '0\n' > "$w/$mode.run.exit"
done
sha256sum -c --quiet "$w/before.sha"
cmp "$w/ref.out" "$w/candidate.out"
grep -Fx 'PASS numeric public forward hostent: 96 no-I/O owned PIE cases, exact capacity and redzones' "$w/candidate.out"
