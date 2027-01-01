#!/usr/bin/env bash
# Run-only x86-64 feasibility build: C/x87 arithmetic follows the pinned source.
set -euo pipefail
sdk=$1
work=$2
mode=${3:--Os}
flags=()
if [[ $mode == -O3 ]]; then
    flags=(-fno-align-jumps -fno-align-functions -fno-align-loops -fno-align-labels
           -fira-region=one -fira-hoist-pressure -freorder-blocks-algorithm=simple
           -fno-prefetch-loop-arrays -fno-tree-ch)
fi
mkdir -p "$work/parts" "$sdk"
cp "$SDK/crt1.o" "$SDK/libvelc.a" "$sdk/"
python3 - "$MUSL_SRC/src/internal/floatscan.c" "$work/ring-algorithm.inc" <<'PY'
from pathlib import Path
import os,sys
src=Path(sys.argv[1]).read_text()
for line in ('#include <ctype.h>', '#include "shgetc.h"', '#include "floatscan.h"'):
    assert src.count(line)==1
    src=src.replace(line+'\n','')
src=src.replace('FILE *f','struct RingInput *f')
src=src.replace('long double __floatscan(', 'static __attribute__((noinline)) long double ring_scan(')
head=src.index('static long double decfloat(')
read=src.index('\n\tj=0;',head)
round_start=src.index('\n\t/* Handle zero specially',read)
round_end=src.index('\n}\n',round_start)+3
assert src[round_end:].startswith('\nstatic long double hexfloat')
round_source=src[round_start:round_end]
reader=src[read:round_start]
src=src[:head]+'''static __attribute__((noinline)) long double ring_round(uint32_t x[KMAX], int k, int j,
    long long lrp, long long dc, int lnz, int bits, int emin, int sign)
{
    static const uint32_t th[] = { LD_B1B_MAX };
    static const int p10s[] = { 10, 100, 1000, 10000, 100000, 1000000, 10000000, 100000000 };
    int i, a, z, rp, e2, denormal = 0;
    int emax = -emin-bits+3;
    long double y, frac = 0, bias = 0;
'''+round_source+'''
static __attribute__((noinline)) long double decfloat(struct RingInput *f, int c, int bits, int emin, int sign, int pok)
{
    uint32_t x[KMAX];
    int j,k,lnz=0,gotdig=0,gotrad=0;
    long long lrp=0,dc=0,e10=0;
'''+reader+'''    return ring_round(x,k,j,lrp,dc,lnz,bits,emin,sign);
}
'''+src[round_end:]
# Guard the wrapped slot without using an unsigned predecessor of zero.
old='if ((a+i & MASK)==z) x[(z=(z+1 & MASK))-1] = 0;'
assert src.count(old)==1
src=src.replace(old,'if ((a+i & MASK)==z) { x[z]=0; z=(z+1 & MASK); }')
if os.environ.get('RUST_RING_SCALE')=='1':
    start=src.index('\n\t/* Drop trailing zeros */')
    end=src.index('\n\t/* Assemble desired bits',start)
    src=src[:start]+'''
    int scaled[3];
    __velc_ring_scale(x, (size_t)k, (uint32_t)j, (int)lrp, scaled);
    a=scaled[0]; z=scaled[1]; e2=scaled[2];
'''+src[end:]
    assert src.count('uint32_t x[KMAX];')==1
    src=src.replace('uint32_t x[KMAX];','uint32_t x[KMAX] = {0};')
    src='extern void __velc_ring_scale(uint32_t *, size_t, uint32_t, int32_t, int32_t *);\n'+src
Path(sys.argv[2]).write_text(src)
PY
cc "$mode" "${flags[@]}" -std=gnu11 -D_GNU_SOURCE -fwrapv -fPIC -ffunction-sections -fdata-sections -frounding-math -fstack-usage \
    -nostdinc -isystem "$MUSL/include" -isystem "$(cc -print-file-name=include)" -I"$work" \
    -c tests/strtod/ring-draft-bridge.c -o "$work/ring-draft.o"
cp crates/velc-strtod/src/{scaled,limbs}.rs "$work"/
cp tests/strtod/ring-draft-fast.rs "$work/ring-fast.rs"
cfg=()
if [[ ${RUST_RING_SCALE:-0} == 1 ]]; then cfg=(--cfg velc_ring_normalize); fi
rustc "${cfg[@]}" --crate-name ring_fast --edition 2024 --crate-type lib --emit=obj -Copt-level=3 -Cpanic=abort \
    -Ccodegen-units=1 -Crelocation-model=pic -Cmetadata=velc --extern "vstd=$VERUS_DIR/libvstd.rlib" \
    -L"dependency=$VERUS_DIR" "$work/ring-fast.rs" -o "$work/ring-fast.o"
ld -r "$work/ring-draft.o" "$work/ring-fast.o" -o "$sdk/strtod.o"
cp "$SDK/scan.o" "$sdk/scan.o"
python3 tools/split_unit.py "$work/parts.a" "$sdk/strtod.o"
mapfile -t old < <(ar t "$sdk/libvelc.a" | grep '^strtod-')
((${#old[@]} > 0))
ar d "$sdk/libvelc.a" "${old[@]}"
(cd "$work/parts"; ar x "$work/parts.a"; ar rcsD "$sdk/libvelc.a" ./*.o)
# Confirm the diagnostic program cannot silently fetch the former strtod unit.
nm -C "$sdk/libvelc.a" >"$work/archive.names"
! grep -E 'decimal_bounded|compact_binary80_plan|float_parse::numeric' "$work/archive.names"
size "$sdk/strtod.o"
awk '/decfloat|ring_scan|ring_round|hexfloat/ {print "DRAFT-STACK", $0}' "$work/ring-draft.su"
