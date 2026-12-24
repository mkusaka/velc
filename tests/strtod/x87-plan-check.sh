#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
core=$(realpath "${1:-target/velc}"); M="$MUSL_PREFIX/lib"
if [[ -n ${VELC_X87_TEST_OUT:-} ]];then
    mkdir -p "$VELC_X87_TEST_OUT"
    d=$(realpath "$VELC_X87_TEST_OUT")
else
    d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
fi
cc -nostdinc -isystem abi/musl/include -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -c tests/strtod/x87-plan-matrix.c -o "$d/matrix.o"
ld -static -z noexecstack -o "$d/musl" "$M/crt1.o" "$d/matrix.o" "$M/libc.a"
ld -static -z noexecstack -o "$d/velc" "$core/crt1.o" "$d/matrix.o" "$core/libvelc.a"
ld -pie -z noexecstack --dynamic-linker "$core/libc.so" -o "$d/pair" "$core/Scrt1.o" "$d/matrix.o" -L"$core" -lc
[[ $(readelf -dW "$d/pair"|awk '$2=="(NEEDED)"{print $NF}') == '[libc.so]' ]]
env -i LC_ALL=C "$d/musl" >"$d/ref";env -i LC_ALL=C "$d/velc" >"$d/native"
env -i LC_ALL=C "$d/pair" >"$d/owned";env -i LC_ALL=C "$M/libc.so" "$d/pair" >"$d/pinned"
cmp "$d/ref" "$d/pinned"
cmp "$d/native" "$d/owned"
python3 - "$d" "${VELC_X87_REQUIRE_ALL_PC:-1}" <<'PY'
from pathlib import Path
import sys
d=Path(sys.argv[1]); ref=(d/"ref").read_text().splitlines(); velc=(d/"native").read_text().splitlines()
assert len(ref)==len(velc)==481 and ref[-1]==velc[-1]=="rows=480"
equal={}
for pc,bits in (("0",24),("2",53),("3",64)):
    pairs=[(a,b) for a,b in zip(ref[:-1],velc[:-1]) if a.split(":")[0]==pc]
    assert len(pairs)==160 and all(a.split(":")[:5]==b.split(":")[:5] for a,b in pairs)
    mismatches=[(a,b) for a,b in pairs if a!=b]
    print(f"x87 PC={bits}: {len(pairs)-len(mismatches)}/{len(pairs)} pinned records agree")
    if mismatches:
        print("  first distinct reference and candidate:",*mismatches[0],sep="\n  ")
    equal[bits]=not mismatches
assert equal[64], "pinned default x87 precision parity failed"
if sys.argv[2]=="1":
    assert all(equal.values()), "requested full x87 precision parity failed (includes reduced precision)"
elif not all(equal.values()):
    print("Reduced-PC parity is not claimed; VELC_X87_REQUIRE_ALL_PC=1 checks all 480 strictly.")
PY
