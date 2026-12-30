set -euo pipefail
test -s tests/fuzz/engine.c && test -s tests/fuzz/restarts.c && test -s tests/fuzz/restarts.py && test -s tests/fuzz/corpus/regex.txt || exit 2
if [[ $(uname -m) == aarch64 ]]; then
 lib=$SDK/lib
else
 source tools/env.sh
 MUSL=$MUSL_PREFIX
 VERUS=$VERUS_DIR
 lib=$PWD/target/velc
fi
test -s "$lib/crt1.o" && test -s "$VERUS/libvstd.rlib" && test -d "$MUSL/include" || exit 2
work=$(mktemp -d)
args=(--musl "$MUSL" --velc "$lib" --verus "$VERUS")
base=7f64a779267640db87da5949c5a1e8e38b5f3691b31bba1bef7072a7dda51f91
git fetch --no-tags --depth=1 origin "$base"
git archive "$base" | tar -xf - -C "$work"
cp tests/fuzz/restarts.{c,py} "$work/tests/fuzz/"
if python3 "$work/tests/fuzz/restarts.py" "${args[@]}" >"$work/old.log" 2>&1; then echo 'old engine unexpectedly passed'; exit 1; fi
cat "$work/old.log"
for tag in T K; do grep -Fx "$tag: table changed" "$work/old.log"; done
echo '::notice title=base::both controls reproduced incorrect publication on 7f64a779'
python3 tests/fuzz/restarts.py "${args[@]}"
echo '::notice title=fixed::both controls rejected before publication'
python3 tests/fuzz/run.py table regex --limit 9000 "${args[@]}" --work "$work/full"
python3 - "$work/full/table.json" <<'PY'
import json,sys
r=json.load(open(sys.argv[1]))['regex']
print('::notice title=regex replay::', {k:r[k] for k in ('executions','excluded','velc_died','late','restarts','musl_interruptions','findings','regions')})
assert not r['restarts'] and not r['musl_interruptions'] and not r['findings'] and r['regions'][0]>0
PY
