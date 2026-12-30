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
old_patch='H4sIALMwNWsAA41UTXPaMBC98yv2xMjFFh9xaIBJJpdee0h7Z2RrHTwREpFkSCaT/96VP8ChU6gPtrT73u569VayLApIkufSgxjnVnh04z2qPDmI0o+dzce50ZJbB9lF96DUEt8gu83mM5lmnKeLeb64u8lgOpnM03SQJMmVDIPRaHQty+MjJLeLNJ7DKHy+AxkKDfnGGIfrAEfr2AaFXMIP+YwxeFGqbq2XUN3MYihK63xnVKK3xsIvB9A9n4DKIXycLOFR6MFbkb+ghG3lwRw03If36ivOoV+HgEwbSbGFj+F3Q2PDlhdFq8GozxHOofWMXHwvVIUs4iEE3N8TP1pdLuSwMVSIQ+E5Lc/AO2tMAR9Q4IEpFHvqUwzUVo+aChu2/GgFn5eTFIiU5KfRuBrIq+IhBr6tnSfXBQ19RbVSurlLU5RZwflsgrM8E7P/kNJZpAuKOkMGYc2mi/gORuEznQVl7aoMzA41uB3mQWcWc0OdoxMUS3hCX1rc1v3L+tsIkgfIjFFBOSFG0/uWb+UatWRdT92yaf6vUEl8bDW25l7U5lwsvlZkcbQQ8p19M0oyjKIYniqFy2Wp96wxcVpyOmD6Re0ZAWqoI2gTCLWrQpzrvKLUQtXMXgPaxEd3qOGk5c7GTUaC3qNMHia8bjaLgpibUvimdN7Yd67NgXV1negnwN+U+IR5rbDCHqLe9/x0Ei89d9hSqo+m2E0pkeWmojmQ3TDWtjZPZ2sH0x1LFkrVw6nphx5gEkH2TtNlcY+U9UjupgmPjaDh+WW22IsUjnebof1H8ASmUTf5ZQEEQiW72yH81wSGQzK3l99XT+/qIpkbs+3S21pXzLWjj1yVBTUNz04/ZP4D+mUxVCMGAAA='
extra_task='regen'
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
    mutants) MUTANTS=2/96 python3 verification/mutants.py --verus "$verus" --jobs "$jobs" "$@" ;;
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
mutants) MUTANTS=2/96 python3 verification/mutants.py --jobs "$jobs" "$@" ;;
suites)
    build
    pattern=$(IFS='|'; echo "$*")
    python3 tools/lab/commands.py . "target/work.json" 2 "$pattern" ;;
script) parser; bash -euo pipefail -c "$*" ;;
command) parser; build; MUSL=$MUSL_PREFIX SDK=$ROOT/target/velc bash -euo pipefail -c "$*" ;;
*) unknown ;;
esac
