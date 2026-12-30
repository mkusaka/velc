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
extra_task='inspect'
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
            echo "$file"
            size "$file/wait.o"; nm -S -C "$file/wait.o" | grep -E 'wait::(normal::finish|unlock_any)|__pthread_mutex_unlock|mtx_unlock'
            objdump -drC --no-show-raw-insn "$file/wait.o" | awk '/<velc_wait::normal::finish>:$/{show=1;next} /^$/{show=0} show && (/xchg|cmp.*\$0x[12],|%fs:|test.*%[ed]i|test.*%dil|R_X86.*wake_at/ || count++<9){gsub(/<[^>]*>/,"");print}' | head -36
        done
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
