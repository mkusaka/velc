#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
candidate=$(realpath "${1:-target/velc}/libc.so"); test -f "$candidate"
fixture=$ROOT/tests/chain
mkdir -p "$ROOT/target/tests"
out=$(mktemp -d "$ROOT/target/tests/linear.XXXXXXXX")
cc=$MUSL_PREFIX/bin/musl-gcc
flags=(-O2 -Wall -Wextra -Werror -fno-builtin)
mkdir "$out/objects"; cd "$out"
for level in $(seq 0 8); do
 prev=$((level-1)); link=(); if ((level>0)); then link+=(-Lobjects -Wl,--no-as-needed,-l:level-"$prev".so "-Wl,-rpath,\$ORIGIN"); fi
 "$cc" "${flags[@]}" -fPIC -DLEVEL="$level" -DPREV="$prev" -shared -Wl,-z,now,-z,text,-soname,level-"$level".so "$fixture/linear-leaf.c" "${link[@]}" -o "objects/level-$level.so"
 if ((level>0));then readelf -dW "objects/level-$level.so" |grep -Fq "[level-$prev.so]"; fi
done
"$cc" "${flags[@]}" -fPIE -pie -Wl,--export-dynamic,--dynamic-linker,"$out/chosen" "$fixture/linear-app.c" -o app
sha256sum app objects/* > hashes
for side in musl velc; do
 target=$MUSL_SO; if [[ $side == velc ]];then target=$candidate;fi
 ln -sfn "$target" chosen
 for n in $(seq 1 8);do
  for pre in $(seq 0 $((n-1)));do env -i LC_ALL=C timeout 8 ./app "$out/objects" "$n" "$pre" 0 > "$side-$n-$pre.out";done
 done
done
python3 - <<'PY'
from pathlib import Path
for n in range(1,9):
 order=''.join(map(str,range(n)))
 for pre in range(n):
  for side in ('musl','velc'):assert Path(f'{side}-{n}-{pre}.out').read_text()==order+':'+order[::-1],(side,n,pre)
PY
# Outside the advertised bound: ordinary reference accepts nine, candidate
# rejects without constructors and without adding records. Reused published tails
# are not removed or reinitialized after a failed attempt.
for pre in 0 3;do
 ln -sfn "$MUSL_SO" chosen; env -i LC_ALL=C timeout 8 ./app "$out/objects" 9 "$pre" 0 >ref-limit
 ln -sfn "$candidate" chosen; env -i LC_ALL=C timeout 8 ./app "$out/objects" 9 "$pre" 1 >refusal
 [[ $(cat ref-limit) == 012345678:876543210 ]]; if ((pre==0));then [[ $(cat refusal) == refused: ]];else [[ $(cat refusal) == refused:210 ]];fi
done
sha256sum -c --quiet hashes
echo 'PASS local linear dependencies: 36 paired same-ELF cases, depths 1..8, 2 explicit nine-image refusals'
