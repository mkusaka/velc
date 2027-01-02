#!/usr/bin/env bash
# Compare the candidate with the integration base and the original scan pin.
set -euo pipefail
scratch=$(mktemp -d)
export ROOT=$PWD
trap 'rm -rf "$scratch"' EXIT
base=9fe1a8c5aaff1ce3078b3dba461a03e6dade013eefb04b4dca93046ef5b346bd
prior=9fe1a8c5aaff1ce3078b3dba461a03e6dade013eefb04b4dca93046ef5b346bd
survey=ac7869c7e740e1eaa2cb4455dc9478c62393be84fa13cf92d77c03a8277ed77c
git fetch --no-tags --depth=1 origin "$base" "$prior" "$survey"
git archive "$survey":tests/slice-survey bench.c run.py | tar xf - -C "$scratch"
cp tests/strtod/pair.py "$scratch"
export TRIAL=bracket-scan-size
case $(uname -m) in
x86_64)
    source tools/env.sh
    export PATH=$PWD/tools/with-crates:$PATH MUSL=$MUSL_PREFIX SDK=$PWD/target/velc
    ;;
aarch64) : "${MUSL:?}" "${SDK:?}" "${VERUS:?}" "${REFS:?}" "${WORK:?}" ;;
*) exit 2 ;;
esac
for ref in "$base" "$prior"; do
    src=$scratch/$ref
    [[ ! -d $src ]] || continue
    mkdir "$src"
    git archive "$ref" | tar xf - -C "$src"
    if [[ $(uname -m) == x86_64 ]]; then
        (cd "$src"; python3 tools/lab/quick.py; bash tools/quick-build.sh default)
    else
        (cd "$src"; tools/aarch64/check.sh "$src/out" "$REFS" "$VERUS" library)
    fi
done
if [[ $(uname -m) == x86_64 ]]; then
    export BASE=$scratch/$base/target/velc PRIOR=$scratch/$prior/target/velc
    prior_objs=$PRIOR current_objs=$SDK
else
    export BASE=$scratch/$base/out/sdk/lib PRIOR=$scratch/$prior/out/sdk/lib
    prior_objs=$scratch/$prior/out/objs current_objs=$WORK/run/objs
fi
size "$prior_objs"/{strtod,scan}.o "$current_objs"/{strtod,scan}.o
sha256sum "$prior_objs"/{strtod,scan}.o "$current_objs"/{strtod,scan}.o
export LINK_SIZE_DETAIL=1 LINK_SIZE_ONLY='printf snprintf fscanf regex'
SDK="$PRIOR" python3 tests/strtod/link-parity-survey.py >"$scratch/prior.size"
python3 tests/strtod/link-parity-survey.py | tee "$scratch/current.size"
python3 - "$scratch/prior.size" "$scratch/current.size" <<'PY'
import json,sys
from pathlib import Path

def read(p):
    result={}
    for line in Path(p).read_text().splitlines():
        if line.startswith('LINKSIZE '):
            r=json.loads(line.split(' ',1)[1])
            key=tuple(r[k] for k in ('case','cpu','layout','which'))
            assert key not in result
            result[key]=r
            if p==sys.argv[1]: print('PRINTF-BASE',line.split(' ',1)[1])
    return result

old,new=map(read,sys.argv[1:])
assert old.keys()==new.keys() and len(new)==16
for k,b in old.items():
    a=new[k]
    delta=[x-y for x,y in zip(a['size'],b['size'])]
    u=a['unwind']-b['unwind']
    if k[0] in ('printf','snprintf') and k[3]=='velc':
        assert sum(delta[:3])<0 and delta[2:]==[0,0], (k,delta)
    else: assert delta==[0,0,0,0] and u==0,(k,delta,u)
    print('PRINTF-DELTA',*k,*delta,'unwind',u)
PY
