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
