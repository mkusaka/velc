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
extra_task='controls'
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
        if ((code==0)); then if [[ $extra_task == controls ]]; then mutants_named --verus "$verus" --jobs "$jobs" wait; run_orders "$verus" "$out"; else compare_wait; if [[ $extra_task == regen ]]; then regen; fi; fi; fi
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
    bash tools/work-static.sh target/work all "$@"; case $extra_task in bench|layout) compare_wait ;; review) compare_wait; parser; export CARGO_TARGET_DIR=$PWD/target/ledger; python3 verification/proof_map.py --test ;; regen) regen ;; controls) mutants_named --jobs "$jobs" wait; run_orders "$VERUS_DIR" target/work; regen ;; orders) run_orders "$VERUS_DIR" target/work ;; esac ;;
mutants) mutants_named --jobs "$jobs" "$@" ;;
suites)
    build
    pattern=$(IFS='|'; echo "$*")
    python3 tools/lab/commands.py . "target/work.json" 2 "$pattern" ;;
script) parser; bash -euo pipefail -c "$*" ;;
command) parser; build; MUSL=$MUSL_PREFIX SDK=$ROOT/target/velc bash -euo pipefail -c "$*" ;;
*) unknown ;;
esac
