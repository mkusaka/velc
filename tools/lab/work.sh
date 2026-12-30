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
for order in 'old/bench.o new/bench.o' 'new/bench.o old/bench.o'; do
    "${cc[@]}" -static -O2 -pthread -fno-pie -no-pie -Wl,--gc-sections run.c $order "${libs[@]}" -o timing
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
