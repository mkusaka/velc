set -euo pipefail
test -s tests/fuzz/engine.c && test -s tests/fuzz/worker.c && test -s tests/fuzz/corpus/regex.txt || exit 2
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
args=(table regex --limit 9000 --musl "$MUSL" --velc "$lib" --verus "$VERUS")
python3 tests/fuzz/run.py "${args[@]}" --work "$work/full"
python3 - "$work/full/table.json" <<'PY'
import json,sys
r=json.load(open(sys.argv[1]))['regex']
print('::notice title=regex replay::', {k:r[k] for k in ('executions','excluded','velc_died','late','restarts','findings','regions')})
assert not r['restarts'] and not r['findings'] and r['regions'][0]>0
PY
git diff -- docs/porting/checks/fuzz.tsv
python3 - "${args[@]}" --work "$work/negative" <<'PY'
import sys,pathlib
sys.path.insert(0,'tests/fuzz')
import run
work=pathlib.Path(sys.argv[-1]); work.mkdir()
case=work/'case.txt'; case.write_bytes((run.HERE/'corpus/regex.txt').read_bytes().splitlines(keepends=True)[0])
run.saved=lambda target:[case]
source=(run.HERE/'worker.c').read_text()
line='input_size = S->sizes[now];'
assert source.count(line)==1
worker=work/'stopped.c'
worker.write_text(source.replace(line,'if (side == VELC && now == 0) _exit(98);\n\t\t\t'+line))
original=run.Build.object
def build(self,name,path):
    original(self,name,worker if name=='worker' else path)
run.Build.object=build
start=run.Build.start
def check(self,*args,**kwargs):
    report=start(self,*args,**kwargs)
    assert report['restarts'] and report['velc_died']
    return report
run.Build.start=check
try:
    run.main()
except SystemExit as ex:
    if 'a worker ended early and its counters are lost' not in str(ex): raise
    print('::notice title=negative::stopped VELC worker rejected by table')
else:
    raise SystemExit('table accepted stopped VELC worker')
PY
