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
extra_task='orders'
if [[ ! ${PROBE:-} ]]; then
    export PROBE=1
    rc=0; log=$(mktemp)
    bash "$0" "$@" > "$log" 2>&1 || rc=$?
    grep '^::notice title=chunk' "$log" || true
    grep -v '^::notice title=chunk' "$log" > "$log.rest" || true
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
set -euo pipefail
# Use musl's thread layout: named locks link their owner into the TLS robust list.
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
for order in 'old/bench.o new/bench.o' 'new/bench.o old/bench.o'; do
    "${MUSL_PREFIX:-$MUSL}/bin/musl-gcc" -static -O2 -pthread -fno-pie -no-pie -Wl,--gc-sections run.c $order deps/rustc/velc_lock.o -o timing
    timeout 150 ./timing >> samples
done
python3 - <<'PY'
from statistics import median,quantiles
from collections import defaultdict
s=defaultdict(list)
for row in open('samples'):
    k,t,i,d=row.split();s[int(k),int(t),int(i)].append(float(d))
for k,name in enumerate(['normal','recursive','checked','shared','shared-rec','shared-checked','C11-rec']):
    for t in (1,2):
        a,b=s[k,t,0],s[k,t,1];assert len(a)==len(b)==40
        print('ns/pair',name,t,*[list(map(lambda v:round(v,3),quantiles(x,method='inclusive'))) for x in (a,b)],'paired',round(median(y/x for x,y in zip(a,b)),4))
PY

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
        if ((code==0)); then compare_wait; if [[ $extra_task == regen ]]; then regen; fi; fi
        exit "$code" ;;
    mutants) python3 verification/mutants.py --verus "$verus" --jobs "$jobs" "$@" ;;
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
    bash tools/work-static.sh target/work all "$@"; case $extra_task in bench|layout) compare_wait ;; review) compare_wait; parser; export CARGO_TARGET_DIR=$PWD/target/ledger; python3 verification/proof_map.py --test ;; regen) regen ;; orders) run_orders "$VERUS_DIR" target/work ;; esac ;;
mutants) python3 verification/mutants.py --jobs "$jobs" "$@" ;;
suites)
    build
    pattern=$(IFS='|'; echo "$*")
    python3 tools/lab/commands.py . "target/work.json" 2 "$pattern" ;;
script) parser; bash -euo pipefail -c "$*" ;;
command) parser; build; MUSL=$MUSL_PREFIX SDK=$ROOT/target/velc bash -euo pipefail -c "$*" ;;
*) unknown ;;
esac
