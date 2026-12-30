set -euo pipefail
base=0d86e1b5f55b464baff319d6232b617fcaa63d16a7101ce63d2890333e4f09e5
scratch=$(mktemp -d)
report() {
 local code=$?
 trap - EXIT
 { grep -E '(^CONTROL |^ISOLATED |^NS (rand|random|bsearch|srandom|initstate|setstate|rand_r|drand48|srand|key-pair) |^CHECKED |text\+data:|\.o$| (s?rand(_r|om)?|[a-z]+48|initstate|setstate|bsearch)$)' "$scratch/output" || true; if ((code)); then tail -c 2600 "$scratch/output"; fi; } | split -b 3200 - "$scratch/result"
 for f in "$scratch"/result*; do
  echo "::notice title=pair ${f##*/}::$(awk '{gsub(/%/,"%25");printf "%s%%0A",$0}' "$f")" >&3
 done
 exit "$code"
}
exec 3>&1 >"$scratch/output" 2>&1
trap report EXIT
mkdir "$scratch/base"
git fetch --no-tags --depth=1 origin "$base" 051dcd1355d21b6bdd9ae0abc2a4e53aef08777a1943473d1ff383a65ac277e6 ac7869c7e740e1eaa2cb4455dc9478c62393be84fa13cf92d77c03a8277ed77c
git archive "$base" | tar -xC "$scratch/base"
git archive 051dcd13 tests/survey-3 | tar -xC "$scratch"
git archive ac7869c7 tests/slice-survey | tar -xC "$scratch"
if [[ $(uname -m) == aarch64 ]]; then
 (cd "$scratch/base"; tools/aarch64/check.sh "$scratch/old" "$REFS" "$VERUS" library)
 export OLD="$scratch/old/sdk/lib" NEW="$SDK/lib"
 oldobj=$scratch/old/objs; newobj=$WORK/run/objs
else
 (cd "$scratch/base"; bash tools/lab/work.sh command true)
 export OLD="$scratch/base/target/velc" NEW="$SDK"
 oldobj=$OLD; newobj=$NEW
fi
for d in "$oldobj" "$newobj"; do
 core=core; if [[ ! -e $d/core.o ]]; then core=velc; fi
 (cd "$d"; size {velc_c,velc_os,velc_lock,velc_thread,mntent,random,"$core"}.o)
 nm -S --size-sort "$d"/{velc_c,velc_os,random,"$core"}.o | grep -E ' (s?rand(_r|om)?|[a-z]+48|initstate|setstate|bsearch)$'
 objdump -d --disassemble=rand "$d/velc_c.o" | grep -A35 '<rand>:'
done
python3 tests/archive/size.py "$MUSL" "$NEW"
for unit in random velc_lock; do
 cmp "$oldobj/$unit.o" "$newobj/$unit.o"
 echo "CONTROL $unit.o identical"
done
bash tests/rng/controls.sh "$scratch"
python3 -u - "$scratch/tests/survey-3/run.py" <<'PY'
import sys
from pathlib import Path
__file__=sys.argv[1]
exec(Path(__file__).read_text().split('    aliases = dict')[0])
libs=[Path(os.environ[k]) for k in ('NEW','OLD')]
marker='    srand(123);'
extra='''    unsigned local_seed=17;
    volatile double d48;
    RUN("rand_r", 262144, r = rand_r(&local_seed), r>=0);
    RUN("srand", 262144, srand(i), 1);
    RUN("drand48", 262144, d48 = drand48(), d48>=0 && d48<1);
    RUN("srandom", 32768, srandom(i), 1);
    static _Alignas(16) char ring[128];
    char *previous = initstate(11,ring,sizeof ring);
    assert(previous);
    RUN("initstate", 32768, p=initstate(i,ring,sizeof ring), p==ring);
    RUN("setstate", 131072, p=setstate(ring), p==ring);
    assert(setstate(previous)==ring);
    pthread_key_t local_key;
    RUN("key-pair", 16384, r=pthread_key_create(&local_key,NULL)||pthread_key_delete(local_key), !r);
'''
text=source.read_text()
assert text.count(marker)==1
source.write_text(text.replace(marker,extra+marker))
with tempfile.TemporaryDirectory() as work:
    os.chdir(work)
    os.environ.update(TZ='UTC0', LC_ALL='C')
    Path('main.c').write_text('int main(void) { return 0; }\n')
    timing()
    Path('own.c').write_text(text[:text.index('int main(')]+'''int main(void) {
        int timed=1; char suffix[1]={0};
        RUN("srand", 4194304, srand(i), 1);
        return 0;
    }''')
    compile_pair('own.c')
    print('ISOLATED srand binaries identical',Path('v').read_bytes()==Path('m').read_bytes())
    samples={'v':[],'m':[]}
    for i in range(20):
        for e in ('vm' if i%2 else 'mv'):
            _,ns,n=run('./'+e).split()
            samples[e].append(int(ns)/int(n))
    print('ISOLATED srand ns new/base',median(samples['v']),median(samples['m']),median(a/b for a,b in zip(samples['v'],samples['m'])))
PY
python3 -u "$scratch/tests/slice-survey/run.py"
