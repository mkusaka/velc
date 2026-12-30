#!/usr/bin/env bash
# work.sh TASK [NAME...]: one part of the checks on the processor of this machine, for work in progress.
# A pass here is no evidence for a release; ci.yml runs everything before a change goes to main.
#
#   verify UNIT...     prove and lint the units, and compare the objects of Verus and rustc
#   mutants UNIT...    the wrong versions of the units; MUTANTS=K/N for a part
#   bounded HARNESS... Kani (AArch64)
#   orders TEST...     the weak memory litmus tests (AArch64)
#   contracts NAME...  the trusted functions against their contracts (AArch64)
#   suites GROUP...    AArch64: groups of tools/aarch64/check.sh
#                      x86-64: the commands of make check that match one of these patterns
#   script COMMAND     a command with the tools but without a library, such as tests/syncfs/negative.sh
#   command COMMAND    a command after a build, with MUSL and SDK set
#
# No name means all. The x86-64 library of "suites" and "command" is built without proofs.
# AArch64 needs WORK, REFS and VERUS as tools/aarch64/check.sh does. On x86-64 run it with ci-x86.sh.
old_patch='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'
extra_task='inspect'
if [[ ! ${PROBE:-} ]]; then
    export PROBE=1
    rc=0; log=$(mktemp)
    bash "$0" "$@" > "$log" 2>&1 || rc=$?
    grep '^::notice title=chunk' "$log" || true
    grep -v '^::notice title=chunk' "$log" > "$log.rest" || true
    grep -E 'of them took|wrong versions rejected|tests, .*wrong versions|verified=|^clean 1/1|^ +[0-9]+ +0 +0 .*wait.o$|^18 tied words' "$log" >> "$log.rest" || true
    tail -40 "$log.rest"
    echo "::notice title=verification::$(tail -c 3700 "$log.rest" | sed 's/%/%25/g' | awk '{printf "%s%%0A",$0}')"
    exit "$rc"
fi
compare_wait() (
    set -euo pipefail
    if [[ $(uname -m) == aarch64 ]]; then
        v=$VERUS; extra=(-Ctarget-feature=-outline-atomics -Cforce-unwind-tables=no)
    else
        v=$VERUS_DIR; extra=()
    fi
    d=$(mktemp -d); mkdir "$d/old" "$d/new" "$d/crates"
    python3 tools/crates.py --plain --out "$d/deps" --verus "$v"
    mapfile -t plain < <(python3 tools/crates.py --plain --out "$d/deps" --verus "$v" --imports rustc) && wait $!
    cp rust-toolchain.toml "$d"; cp -R crates/velc-wait "$d/crates/"; cd "$d"
    for version in new old; do
        if [[ $version == old ]]; then echo "$old_patch" | base64 -d | gzip -d | git apply -R; fi
        rustc --crate-name velc_wait --crate-type lib --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 -Cmetadata=velc --emit obj -D warnings "${extra[@]}" "${plain[@]}" --extern "vstd=$v/libvstd.rlib" -L "dependency=$v" -o "$version/wait.o" crates/velc-wait/src/standalone.rs
        (cd "$version"; objdump -dr wait.o > wait.asm; size wait.o; sha256sum wait.o; nm -S wait.o | grep -E '(pthread_mutex_(un)?lock|mtx_(un)?lock)$')
    done
    if cmp -s old/wait.o new/wait.o; then cmp old/wait.asm new/wait.asm; echo OBJECT-DISASSEMBLY-identical; exit; fi
    diff -u old/wait.asm new/wait.asm | grep '^@@' || true
    if [[ $extra_task == inspect ]]; then
        for file in old new; do
            objdump -drC "$file/wait.o" > "$file/decoded"
        done
        python3 - <<'PY'
from pathlib import Path
import difflib,re
for name in ('velc_wait::normal::finish','__pthread_mutex_unlock','mtx_unlock','__pthread_cond_timedwait'):
    def body(version):
        text=Path(version,'decoded').read_text(); start=re.search(r'^0+ <'+name+r'>:\n',text,re.M)
        return text[start.end():].split('\n\n',1)[0].splitlines() if start else []
    a,b=body('old'),body('new')
    def branches(lines):
        return [m[1] for l in lines if (m:=re.search(r'^\s*[a-f0-9]+:\s*[a-f0-9][a-f0-9\s]*\t(j\w+|call\w*|b(?:\.\w+)?|bl|cbn?z|tbn?z)\s',l))]
    print(name,'identical' if a==b and a else 'diff',len(a),len(b),'branches',branches(a),branches(b))
    lines=list(difflib.unified_diff(a,b,n=1)); print('\n'.join(lines[:26]))
PY
        exit 0
    fi
set -euo pipefail
# Named locks link their owner into the TLS robust list. AArch64 uses the native thread layout.
for version in old new; do
    nm -g --defined-only "$version/wait.o" | awk -v tag="$version" 'NF==3 {print $3,tag "_" $3}' > "$version/names"
    objcopy --redefine-syms="$version/names" "$version/wait.o" "$version/bench.o"
done
cat > run.c <<'C'
#define _GNU_SOURCE
#include <assert.h>
#include <pthread.h>
#include <sched.h>
#include <time.h>
#include <stdio.h>
#include <stdint.h>
#include <string.h>
typedef int op(void *);
extern op old___pthread_mutex_lock,old___pthread_mutex_unlock,new___pthread_mutex_lock,new___pthread_mutex_unlock;
extern op old_mtx_lock,old_mtx_unlock,new_mtx_lock,new_mtx_unlock;
static op *locks[]={old___pthread_mutex_lock,new___pthread_mutex_lock,old_mtx_lock,new_mtx_lock};
static op *unlocks[]={old___pthread_mutex_unlock,new___pthread_mutex_unlock,old_mtx_unlock,new_mtx_unlock};
static _Alignas(64) uint32_t word[16];
static _Alignas(64) unsigned long value;
static pthread_barrier_t start,done;
static int cpu[2],n,which;
static void pin(int i){cpu_set_t set;CPU_ZERO(&set);CPU_SET(cpu[i],&set);assert(!sched_setaffinity(0,sizeof set,&set));}
static void run(void){op *lock=locks[which],*unlock=unlocks[which];for(int i=0;i<n;i++){assert(!lock(word));value++;assert(!unlock(word));}}
static void *peer(void *p){pin(1);for(;;){pthread_barrier_wait(&start);if(!n)return 0;run();pthread_barrier_wait(&done);}}
static long stamp(void){struct timespec ts;assert(!clock_gettime(CLOCK_MONOTONIC,&ts));return 1000000000L*ts.tv_sec+ts.tv_nsec;}
int main(void){
    cpu_set_t allowed;assert(!sched_getaffinity(0,sizeof allowed,&allowed));int j=0;
    for(int i=0;i<CPU_SETSIZE&&j<2;i++)if(CPU_ISSET(i,&allowed))cpu[j++]=i;
    assert(j==2);pin(0);pthread_t tid;assert(!pthread_barrier_init(&start,0,2));assert(!pthread_barrier_init(&done,0,2));assert(!pthread_create(&tid,0,peer,0));
    unsigned kind[]={0,1,2,128,129,130,1};
    for(int r=0;r<=20;r++)for(int k=0;k<7;k++)for(int t=1;t<=2;t++)for(int i=0;i<2;i++){
        memset(word,0,sizeof word);word[0]=kind[k];which=(i^(r&1))+(k==6?2:0);
        n=t==1?300000:65000;value=0;long begin=stamp();if(t==2)pthread_barrier_wait(&start);run();if(t==2)pthread_barrier_wait(&done);
        long delta=stamp()-begin;assert(value==n*t && !word[1] && !word[2]);if(r)printf("%d %d %d %.4f\n",k,t,which&1,(double)delta/value);
    }
    n=0;pthread_barrier_wait(&start);assert(!pthread_join(tid,0));
}
C
if [[ $(uname -m) == aarch64 ]]; then
    (cd "$OLDPWD"; tools/aarch64/check.sh "$WORK/run" "$REFS" "$VERUS" library)
    cc=("$SDK/bin/velc-cc" -mno-outline-atomics)
    libs=()
else
    cc=("$MUSL_PREFIX/bin/musl-gcc")
    libs=(deps/rustc/velc_lock.o)
fi
for align in natural line; do
if [[ $align == line ]]; then
    for version in old new; do
        mapfile -t sections < <(objdump -h "$version/bench.o" | awk '$2~/^.text/ {print "--set-section-alignment=" $2 "=64"}')
        objcopy "${sections[@]}" "$version/bench.o"
    done
fi
: > samples
for order in 'old/bench.o new/bench.o' 'new/bench.o old/bench.o'; do
    "${cc[@]}" -static -O2 -pthread -fno-pie -no-pie -Wl,--gc-sections run.c $order "${libs[@]}" -o timing
    timeout 150 ./timing >> samples
done
echo "$align"
python3 - <<'PY'
from statistics import median,quantiles
from collections import defaultdict
s=defaultdict(list)
for row in open('samples'):
    k,t,i,d=row.split();s[int(k),int(t),int(i)].append(float(d))
for k,name in enumerate(['normal','recursive','checked','shared','shared-rec','shared-checked','C11-rec']):
    for t in (1,2):
        a,b=s[k,t,0],s[k,t,1];assert len(a)==len(b)==40
        print(name,t,*[list(map(lambda v:round(v,3),quantiles(x,method='inclusive'))) for x in (a,b)],round(median(y/x for x,y in zip(a,b)),4))
PY
done

)
run_orders() {
    python3 verification/writes.py --wrong
    CARGO_NET_OFFLINE=false python3 - --verus "$1" --out "$2/orders" --jobs 3 <<'PY'
import sys
sys.path.insert(0, 'verification')
import orders as o
o.TESTS = {k:v for k,v in o.TESTS.items() if k in ('mutex2','mutex3','borrowed2','retire2','named2','cond2','again_mutex2')}
o.ROWS = [r for r in o.ROWS if r[0] == o.NORMAL]
print(o.TESTS, [x[1] for x in o.ROWS])
sys.exit(o.main())
PY
}
mutants_named() {
    python3 - "$@" <<'PY'
import sys
sys.path.insert(0,'verification')
import mutants as m
names='__pthread_mutex_unlock mtx_unlock unlock_entry unlock_and_end lock keeps let_go give_back finish unlock unlock_any unlock_answer mutex_unlock destroy mtx_destroy pthread_mutex_destroy retire record_end on_take on_release open_mutex'.split()
m.ROWS=[r for r in m.ROWS if r[0]=='wait' and r[1] in ('normal.rs','standalone.rs','mutex_state.rs','c11.rs') and (r[2] in names or r[2] in (None,'const'))]
print(sorted(set(str(r[2]) for r in m.ROWS)), len(m.ROWS))
sys.exit(m.main())
PY
}
regen() (
    if [[ $(uname -m) == x86_64 ]]; then parser; else CARGO_NET_OFFLINE=false cargo fetch --quiet --locked --manifest-path tools/ledger/Cargo.toml; fi
    export CARGO_TARGET_DIR=$PWD/target/ledger
    gens=(tools/ledger/ledger.py verification/proof_map.py verification/contracts.py tests/contracts/table.py)
    for t in "${gens[@]}"; do python3 "$t"; done
    python3 tools/ledger/ledger.py
    for t in "${gens[@]}"; do python3 "$t" --check; done
    python3 tools/ledger/test.py; python3 verification/proof_map.py --test
    git diff --stat -- docs/porting tests/contracts
    git diff --binary -- docs/porting tests/contracts | xz -9 | base64 -w 3500 > target/payload
    [[ $(wc -l < target/payload) -le 8 ]]
    i=0; while read -r line; do ((++i)); echo "::notice title=chunk$i::$line"; done < target/payload
)
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.."
task=${1:?TASK}
shift
jobs=${JOBS:-$(nproc)}
export PYTHONDONTWRITEBYTECODE=1 VELC_VERIFY_JOBS=${VELC_VERIFY_JOBS:-4}
unknown() { echo "no task $task on $(uname -m)" >&2; exit 2; }

if [[ $(uname -sm) == 'Linux aarch64' ]]; then
    verus=$(realpath -- "${VERUS:?}")
    export VERUS_Z3_PATH=$verus/z3 VERUS=$verus MUSL=$REFS/musl-prefix SDK=$WORK/run/sdk
    out=$WORK/run
    mkdir -p "$out/log"
    build() { tools/aarch64/check.sh "$out" "$REFS" "$verus" build "$@"; }
    if [[ $extra_task == inspect ]]; then compare_wait; exit; fi
    case $task in
    verify)
        python3 - "$@" <<'P'
import sys
sys.path.insert(0, "tools/aarch64")
import build
unknown = set(sys.argv[1:]) - {u[0] for u in build.units(None)}
if unknown:
    sys.exit(f"no such units: {sorted(unknown)}; files of a crate that is no unit are proved in the units that include them")
P
        code=0
        python3 tools/aarch64/build.py --lint --out "$out/lint" --verus "$verus" --jobs "$jobs" "$@" || code=$?
        python3 tools/aarch64/verify.py --out "$out/verify" --verus "$verus" --jobs "$jobs" "$@" || code=$?
        if ((code)); then
            for log in "$out"/verify/*.verus.log; do
                if grep -q '^error' "$log"; then echo "== $log"; grep -A14 '^error' "$log" | head -n 300; fi
            done
        fi
        if ((code==0)); then if [[ $extra_task == controls ]]; then mutants_named --verus "$verus" --jobs "$jobs" wait; run_orders "$verus" "$out"; compare_wait; else compare_wait; if [[ $extra_task == regen ]]; then regen; fi; fi; fi
        exit "$code" ;;
    mutants) mutants_named --verus "$verus" --jobs "$jobs" "$@" ;;
    bounded)
        python3 verification/bounded.py --kani "$REFS/kani" --vstd "$REFS/verus/source/vstd" --out "$out/bounded" \
            --jobs $((jobs / 2 + 1)) "$@" ;;
    orders) run_orders "$verus" "$out" ;;
    contracts)
        build
        python3 tests/contracts/run.py --verus "$verus" --lib "$SDK/lib" --out "$out/contracts" --jobs "$jobs" "$@" ;;
    suites)
        code=0
        build "$@" || code=$?
        for failed in "$out"/log/*.failed; do
            [[ ! -e $failed ]] || { echo "== $failed"; tail -n 60 "${failed%.failed}.log"; }
        done
        exit "$code" ;;
    script) bash -euo pipefail -c "$*" ;;
    command) build; bash -euo pipefail -c "$*" ;;
    *) unknown ;;
    esac
    exit
fi

[[ $(uname -sm) == 'Linux x86_64' ]] || { echo 'needs Linux' >&2; exit 2; }
source tools/env.sh
# The parser of tools/ledger, which no cache of this machine has; Cargo.lock has the hashes.
parser() {
    CARGO_NET_OFFLINE=false cargo fetch --quiet --locked --manifest-path tools/ledger/Cargo.toml ||
        echo 'no crates for tools/ledger: ledger.py, contracts.py and proof_map.py cannot run here' >&2
}
build() {
    python3 tools/lab/quick.py
    bash tools/quick-build.sh "${MODE:-matrix}"
}
if [[ $extra_task == inspect ]]; then compare_wait; exit; fi
case $task in
verify)
    known=" $(python3 verification/components.py modules) ldso "
    for unit; do
        # The core and the startup code are proved by the whole build only.
        [[ $known == *" $unit "* ]] || set --
    done
    if (($# == 0)); then
        # Work in progress has no pin yet.
        sed '/^python3 verification\/boundary\.py$/d' tools/build.sh >tools/work-build.sh
        exec bash tools/work-build.sh default
    fi
    # The script of the release with other units, so that the options are the same.
    sed 's/^    all) modules+=(ldso) ;;$/    all) modules=("${@:3}") ;;/' tools/static.sh >tools/work-static.sh
    ! cmp -s tools/static.sh tools/work-static.sh || { echo 'tools/static.sh changed; adapt work.sh' >&2; exit 2; }
    mkdir -p target/work
    bash tools/work-static.sh target/work all "$@"; case $extra_task in bench|layout|inspect) compare_wait ;; review) compare_wait; parser; export CARGO_TARGET_DIR=$PWD/target/ledger; python3 verification/proof_map.py --test ;; regen) regen ;; controls) mutants_named --jobs "$jobs" wait; run_orders "$VERUS_DIR" target/work; regen ;; orders) run_orders "$VERUS_DIR" target/work ;; esac ;;
mutants) mutants_named --jobs "$jobs" "$@" ;;
suites)
    build
    pattern=$(IFS='|'; echo "$*")
    python3 tools/lab/commands.py . "target/work.json" 2 "$pattern" ;;
script) parser; bash -euo pipefail -c "$*" ;;
command) parser; build; MUSL=$MUSL_PREFIX SDK=$ROOT/target/velc bash -euo pipefail -c "$*" ;;
*) unknown ;;
esac
