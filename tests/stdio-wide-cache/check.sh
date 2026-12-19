#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname "$0")" && pwd)
source "$here/../../tools/env.sh"
candidate=$(realpath "${1:?compiled candidate target}")
prior=
if (( $#==2 )); then prior=$(realpath "$2"); fi
test "$#" -le 2
out=$(mktemp -d); trap 'rm -rf -- "$out"' EXIT
m="$MUSL_PREFIX/lib"
"$MUSL_PREFIX/bin/musl-gcc" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fno-pie -c "$here/fixture.c" -o "$out/common.o"
link() {
    local tag=$1 crt=$2 archive=$3
    ld -static -z noexecstack -Map "$out/$tag.map" -o "$out/$tag" "$crt" "$out/common.o" "$archive"
    test -z "$(nm -u "$out/$tag")"
    if readelf -lW "$out/$tag" | grep -E 'INTERP|DYNAMIC'; then return 1; fi
    timeout --kill-after=1s 10s env -i LC_ALL=C "$out/$tag" >"$out/$tag.out" 2>"$out/$tag.err"
    test ! -s "$out/$tag.err"
    test "$(wc -l <"$out/$tag.out")" = 2496
}
link candidate "$candidate/crt1.o" "$candidate/libvelc.a"
grep -F "$candidate/libvelc.a(stdio.o)" "$out/candidate.map" >/dev/null
link pinned "$m/crt1.o" "$m/libc.a"
if [[ -n "$prior" ]]; then
    link prior "$prior/crt1.o" "$prior/libvelc.a"
    grep -F "$prior/libvelc.a(stdio.o)" "$out/prior.map" >/dev/null
    cmp "$out/prior.out" "$out/candidate.out"
fi
python3 - "$out/candidate.out" "$out/pinned.out" <<'PY'
import hashlib
from pathlib import Path
import sys

v, m = (Path(f).read_bytes() for f in sys.argv[1:])
assert hashlib.sha256(v).hexdigest() == "438583c701501f60db78ea33b56a68964fe49e82db1244562e45ad5d5d1781a3"
assert hashlib.sha256(m).hexdigest() == "b341cf3e53b95dc470054d93e021dcd9f831f85b4ad41b058b4c77b09931c961"
a, b = v.splitlines(), m.splitlines()
assert len(a) == len(b) == 2496
diffs = 0
for x, y in zip(a,b):
    x, y = x.split(), y.split()
    assert len(x) == len(y) == 9 and x[:5] == y[:5] and x[6:] == y[6:]
    diffs += x[5] != y[5]
assert diffs == 74
print("PASS native wide cache: 2496 guarded prior records, 74 retained pinned errno differences")
PY
