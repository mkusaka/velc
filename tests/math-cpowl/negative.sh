#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.."; source tools/env.sh
c=$(realpath "${1:-target/velc}")
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cp crates/velc-x87round/src/* "$d/"
sed -i 's/\bfucomip\b/fcomip/g' "$d/cpowl.S"
! cmp -s crates/velc-x87round/src/cpowl.S "$d/cpowl.S"
verus --compile --crate-name velc_x87round --crate-type lib --edition 2024 -Cpanic=abort \
 -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -o "$d/mutant.o" "$d/standalone.rs"
"$MUSL_PREFIX/bin/musl-gcc" -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -c tests/math-cpowl/strict.c -o "$d/strict.o"
ld -static -z noexecstack "$c/crt1.o" "$d/strict.o" "$c/libvelc.a" -o "$d/good"
ld -static -z noexecstack "$c/crt1.o" "$d/strict.o" "$d/mutant.o" "$c/libvelc.a" -o "$d/bad"
python3 - "$d/good" "$d/bad" <<'PY'
import subprocess,sys
from struct import Struct
fmt=Struct('<QQIiHHHHHHI')
with subprocess.Popen([sys.argv[1]],stdout=subprocess.PIPE) as a, subprocess.Popen([sys.argv[2]],stdout=subprocess.PIPE) as b:
    n=bad=0
    while x:=a.stdout.read(fmt.size):
        u,v=fmt.unpack(x),fmt.unpack(b.stdout.read(fmt.size))
        if u!=v:
            assert u[:7]==v[:7] and u[8:]==v[8:] and (u[7]^v[7])==1
            bad+=1
        n+=1
    assert not b.stdout.read(1) and a.wait()==b.wait()==0
assert n==240000 and bad>0
print(f'PASS cpowl ordered comparison native negative: {bad} extra invalid statuses')
PY
