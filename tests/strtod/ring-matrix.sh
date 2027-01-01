#!/usr/bin/env bash
set -euo pipefail
: "${SDK:?}" "${PRIOR:?}" "${MUSL:?}"
root=$PWD
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
cd "$out"
cc=$MUSL/bin/musl-gcc
for target in defaults reduced traps witness dump range; do
    case $target in
        defaults) src=tests/strtold/differential.c;;
        reduced) src=tests/strtod/reduced-pc-heldout.c;;
        traps) src=tests/strtold/x87-traps.c;;
        witness) src=tests/strtold/ring-witness.c;;
        dump) src=tests/strtod/ring-witness-dump.c;;
        range) src=tests/strtod/ring-range-traps.c;;
    esac
    if [[ $target == defaults ]]; then
        python3 - "$root/$src" <<'PY' >raw.c
from pathlib import Path
import sys
s=Path(sys.argv[1]).read_text()
s=s.replace('static locale_t utf;', '#undef strtold\nstatic locale_t utf;')
s=s.replace('once_in_utf(s,&end)', 'in_utf(s,&end)')
print(s)
PY
        "$cc" -O2 -ffreestanding -fno-builtin -Wall -Wextra -Werror -Wno-unused-function -fno-pie -I"$root/tests/strtold" -c raw.c -o defaults.o
    else
        "$cc" -O2 -ffreestanding -fno-builtin -Wall -Wextra -Werror -fno-pie -c "$root/$src" -o "$target.o"
    fi
done
python3 - "$root/tests/strtold/minstack.c" <<'PY' >stack.c
from pathlib import Path
import sys
s=Path(sys.argv[1]).read_text()
s=s.replace('int main(void){','int main(int argc, char **argv){\n    if(argc != 2) return 1;\n    size_t size = strtoul(argv[1],0,10);')
s=s.replace('24576','(size+8192)').replace('16384','size')
print(s)
PY
"$cc" -O2 -fno-builtin -fno-pie -c stack.c -o stack.o
printf 'int main(void) { return 0; }\n' | "$cc" -O2 -fno-pie -x c -c - -o empty.o
for side in main ring musl; do
    case $side in
        main) sdk=$PRIOR; archive=$sdk/libvelc.a;;
        ring) sdk=$SDK; archive=$sdk/libvelc.a;;
        musl) sdk=$MUSL/lib; archive=$sdk/libc.a;;
    esac
    for t in defaults reduced traps stack witness dump range; do
        ld -static -z noexecstack -o "$side-$t" "$sdk/crt1.o" "$t.o" "$archive"
    done
    for sym in fscanf sscanf strtod strtold; do
        ld -static -z noexecstack -u "$sym" -o "$side-$sym" "$sdk/crt1.o" empty.o "$archive"
        size "$side-$sym"
    done
done
FP80_STRESS=fresh FP80_SEED=51405219 python3 "$root/tests/strtold/corpus.py"
ulimit -c 0
for side in main ring musl; do
    env -i LC_ALL=C "./$side-defaults" <corpus.txt >"$side.bin" 3>/dev/null
    env -i LC_ALL=C "./$side-reduced" 3205594171 >"$side.txt" 3>/dev/null
    if "./$side-traps" 3>/dev/null; then echo "TRAPS $side pass"; else echo "TRAPS $side fail"; fi
    "./$side-range" >"$side-range.txt"
    for n in 4096 8192 12288 16384 20480 24576 32768; do
        if "./$side-stack" "$n" 3>/dev/null; then rc=0; else rc=$?; fi
        echo "STACK $side $n $rc"
        if ((rc==0)); then break; fi
    done
done
python3 - <<'PY' >ring-large.txt
import sys
sys.set_int_max_str_digits(0)
base=(2**64+5)*5**16446
pad=36837-len(str(base))
assert pad==25322
for d in (-1,0,1): print(f'{base*10**pad+d}e{-16446-pad}!')
PY
for side in main ring musl; do
    for input in ring-witness.txt ring-large.txt; do
        "./$side-dump" <"$input" 3>"$side-$input.trace" | awk -v side="$side" -v file="$input" '{print "WITNESS",side,file,NR-2,$0}'
    done
done
python3 - <<'PY'
from collections import Counter
from pathlib import Path
import struct
order=('main','ring','musl')
for trace in Path('.').glob('*.trace'):
    for row in struct.iter_unpack('<8q', trace.read_bytes()):
        print('TRACE',trace.name,*row)
rows = [list(struct.iter_unpack('<IBBH Q iiii', Path(name+'.bin').read_bytes())) for name in order]
corpus=Path('corpus.txt').read_text().splitlines()
counts = Counter()
by_radix = Counter()
shown = Counter()

def category(a,b,c):
    if a==b==c: return 'agree'
    if b==c: return 'toward-musl'
    if a==c: return 'regression'
    if a==b: return 'legacy'
    return 'all-different'

for a,b,c in zip(*rows,strict=True):
    assert a[:3]==b[:3]==c[:3]
    for key, i, j in [('value',3,5),('end',5,6),('errno',6,7),('flags',7,8)]:
        cat=category(a[i:j],b[i:j],c[i:j]); counts[key,cat]+=1
        inp=corpus[a[0]]
        radix='hex' if inp.strip().lstrip('+-').lower().startswith('0x') else 'other'
        by_radix[radix,key,cat]+=1
        if cat!='agree' and shown[radix,key,cat]<2:
            print('DEFAULT-DIFF',radix,key,cat,len(inp),inp[:64],a[:3],a[i:j],b[i:j],c[i:j]); shown[radix,key,cat]+=1
print('DEFAULT rows',len(rows[0]),*sorted(counts.items()))
for r in ('hex','other'):
    print('DEFAULT radix',r,*sorted(((key,cat),n) for (radix,key,cat),n in by_radix.items() if radix==r))
assert all(cat in ('agree', 'toward-musl') for _,cat in counts), counts
rows=[Path(name+'.txt').read_text().splitlines() for name in order]
counts=Counter(category(a,b,c) for a,b,c in zip(*rows,strict=True))
for cat in ('toward-musl','regression','legacy','all-different'):
    for i,a,b,c in [(i,a,b,c) for i,(a,b,c) in enumerate(zip(*rows,strict=True)) if category(a,b,c)==cat][:3]:
        print('REDUCED-DIFF',cat,i,a,b,c)
print('REDUCED rows',len(rows[0]),*sorted(counts.items()))
assert set(counts) <= {'agree', 'toward-musl'}, counts
rows=[Path(name+'-range.txt').read_text().splitlines() for name in order]
counts=Counter()
for a,b,c in zip(*rows,strict=True):
    assert a[:-2]==b[:-2]==c[:-2]
    cat=category(a,b,c)
    counts[cat]+=1
    if cat!='agree' and counts[cat]<=8:
        print('RANGE-DIFF',cat,a,b[-2:],c[-2:])
assert len(rows[0])==2880
print('RANGE rows',len(rows[0]),*sorted(counts.items()))
assert set(counts) <= {'agree', 'toward-musl'}, counts
PY
