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
extra_task='verify'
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
