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
