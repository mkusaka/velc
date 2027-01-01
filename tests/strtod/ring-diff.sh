#!/usr/bin/env bash
set -euo pipefail
: "${SDK:?}" "${PRIOR:?}" "${MUSL:?}"
root=$PWD
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
cd "$out"
"$MUSL/bin/musl-gcc" -O2 -ffreestanding -fno-builtin -Wall -Wextra -Werror -fno-pie \
    -c "$root/tests/strtold/differential.c" -o defaults.o
"$MUSL/bin/musl-gcc" -O2 -fno-builtin -Wall -Wextra -Werror -fno-pie \
    -c "$root/tests/strtod/reduced-pc-heldout.c" -o reduced.o
"$MUSL/bin/musl-gcc" -O2 -fno-builtin -Wall -Wextra -Werror -fno-pie \
    -c "$root/tests/strtold/x87-traps.c" -o traps.o
for side in main ring; do
    sdk=$PRIOR
    [[ $side != ring ]] || sdk=$SDK
    for t in defaults reduced traps; do
        ld -static -z noexecstack -o "$side-$t" "$sdk/crt1.o" "$t.o" "$sdk/libvelc.a"
    done
    printf 'int main(void) { return 0; }\n' | "$MUSL/bin/musl-gcc" -O2 -fno-pie -x c -c - -o empty.o
    for sym in fscanf sscanf strtod strtold; do
        ld -static -z noexecstack -u "$sym" -o "$side-$sym" "$sdk/crt1.o" empty.o "$sdk/libvelc.a"
        size "$side-$sym"
    done
done
FP80_STRESS=fresh FP80_SEED=51405219 python3 "$root/tests/strtold/corpus.py"
for side in main ring; do
    env -i LC_ALL=C "./$side-defaults" <corpus.txt >"$side.bin"
    env -i LC_ALL=C "./$side-reduced" 3205594171 >"$side.txt"
    if "./$side-traps"; then echo "TRAPS $side pass"; else echo "TRAPS $side fail"; fi
done
python3 - <<'PY'
from collections import Counter
from pathlib import Path
import struct
rows = [list(struct.iter_unpack('<IBBH Q iiii', Path(name+'.bin').read_bytes())) for name in ('main','ring')]
corpus=Path('corpus.txt').read_text().splitlines()
counts = Counter()
for a,b in zip(*rows,strict=True):
    assert a[:3]==b[:3]
    if a!=b:
        fields=tuple(n for n,i in [('value',3),('value',4),('end',5),('errno',6),('flags',7)] if a[i]!=b[i])
        counts[fields]+=1
        if sum(counts.values())<=8:
            inp=corpus[a[0]]
            print('DEFAULT-DIFF',len(inp),inp[:90],a,b)
print('DEFAULT',len(rows[0]),'different',sum(counts.values()),counts)
rows=[Path(name+'.txt').read_text().splitlines() for name in ('main','ring')]
changes=[(i,a,b) for i,(a,b) in enumerate(zip(*rows,strict=True)) if a!=b]
for i,a,b in changes[:8]: print('REDUCED-DIFF',i,a,b)
print('REDUCED',len(rows[0]),'different',len(changes))
PY
