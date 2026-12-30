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
