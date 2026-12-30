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
extra_task='bench'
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
# The driver uses system threads. Only the tested calls go to the two wait.o files.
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
typedef int op(void *);
extern op old___pthread_mutex_lock,old___pthread_mutex_unlock,new___pthread_mutex_lock,new___pthread_mutex_unlock;
extern op old_mtx_lock,old_mtx_unlock,new_mtx_lock,new_mtx_unlock;
static op *locks[]={old___pthread_mutex_lock,new___pthread_mutex_lock,old_mtx_lock,new_mtx_lock};
static op *unlocks[]={old___pthread_mutex_unlock,new___pthread_mutex_unlock,old_mtx_unlock,new_mtx_unlock};
static _Alignas(64) uint64_t word[8];
static _Alignas(64) unsigned long value;
static pthread_barrier_t start,done;
static int cpu[2],n,t,which;
static void pin(int i){ cpu_set_t set; CPU_ZERO(&set); CPU_SET(cpu[i],&set); assert(!pthread_setaffinity_np(pthread_self(),sizeof set,&set)); }
static void run(void){op *lock=locks[which],*unlock=unlocks[which];for(int i=0;i<n;i++){assert(!lock(word));value++;assert(!unlock(word));}}
static void *peer(void *p){pin(1);for(;;){pthread_barrier_wait(&start);if(!n)return 0;run();pthread_barrier_wait(&done);}}
static long stamp(void){struct timespec ts;assert(!clock_gettime(CLOCK_MONOTONIC,&ts));return 1000000000L*ts.tv_sec+ts.tv_nsec;}
int main(void){cpu_set_t allowed;assert(!sched_getaffinity(0,sizeof allowed,&allowed));int j=0;for(int i=0;i<CPU_SETSIZE&&j<2;i++)if(CPU_ISSET(i,&allowed))cpu[j++]=i;assert(j==2);pin(0);
pthread_t tid;assert(!pthread_barrier_init(&start,0,2));assert(!pthread_barrier_init(&done,0,2));assert(!pthread_create(&tid,0,peer,0));
for(int r=0;r<41;r++)for(t=1;t<=2;t++)for(int i=0;i<4;i++){which=i^(r&1); n=t==1?2000000:400000;value=0;long begin=stamp();if(t==2)pthread_barrier_wait(&start);run();if(t==2)pthread_barrier_wait(&done);long delta=stamp()-begin;assert(value==n*t);if(r)printf("%d %d %d %.4f\n",r,t,which,(double)delta/value);}
n=0;pthread_barrier_wait(&start);assert(!pthread_join(tid,0));}
C
libs=(deps/rustc/velc_lock.o)
for order in 'old/bench.o new/bench.o' 'new/bench.o old/bench.o'; do
    gcc -O2 -pthread -fno-pie -no-pie -Wl,--gc-sections run.c $order -Wl,--start-group "${libs[@]}" -Wl,--end-group -o timing
    timeout 120 ./timing >> samples
done
python3 - <<'PY'
from statistics import median,quantiles
from collections import defaultdict
s=defaultdict(list)
for row in open('samples'):
    r,t,i,d=row.split();s[int(t),int(i)].append(float(d))
for t in [1,2]:
    for k in [0,2]:
        a,b=s[t,k],s[t,k+1];assert len(a)==len(b)==80
        print('ns/pair',t,'threads',('pthread','C11')[k//2],'old/new quartiles',*[list(map(lambda v:round(v,3),quantiles(x,method='inclusive'))) for x in (a,b)],'paired median ratio',round(median(y/x for x,y in zip(a,b)),4))
PY

)
run_orders() {
    python3 verification/writes.py --wrong
    CARGO_NET_OFFLINE=false python3 - --verus "$1" --out "$2/orders" --jobs 3 <<'PY'
import sys
sys.path.insert(0, 'verification')
import orders as o
o.TESTS = {k:v for k,v in o.TESTS.items() if k in ('mutex2','mutex3','borrowed2','retire2','cond2','again_mutex2')}
o.ROWS = [r for r in o.ROWS if r[0] == o.NORMAL]
print(o.TESTS, [x[1] for x in o.ROWS])
sys.exit(o.main())
PY
}
regen() (
    parser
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
        if ((code==0)); then compare_wait; fi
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
    bash tools/work-static.sh target/work all "$@"; case $extra_task in bench) compare_wait ;; regen) regen ;; orders) run_orders "$VERUS_DIR" target/work ;; esac ;;
mutants) python3 verification/mutants.py --jobs "$jobs" "$@" ;;
suites)
    build
    pattern=$(IFS='|'; echo "$*")
    python3 tools/lab/commands.py . "target/work.json" 2 "$pattern" ;;
script) parser; bash -euo pipefail -c "$*" ;;
command) parser; build; MUSL=$MUSL_PREFIX SDK=$ROOT/target/velc bash -euo pipefail -c "$*" ;;
*) unknown ;;
esac
