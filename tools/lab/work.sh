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
mutants) mutants_named --jobs "$jobs" "$@" ;;
suites)
    build
    pattern=$(IFS='|'; echo "$*")
    python3 tools/lab/commands.py . "target/work.json" 2 "$pattern" ;;
script) parser; bash -euo pipefail -c "$*" ;;
command) parser; build; MUSL=$MUSL_PREFIX SDK=$ROOT/target/velc bash -euo pipefail -c "$*" ;;
*) unknown ;;
esac
