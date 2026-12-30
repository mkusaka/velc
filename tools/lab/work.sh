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
extra_task='proofs'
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
    if cmp -s old/wait.o new/wait.o; then cmp old/wait.asm new/wait.asm; echo OBJECT-DISASSEMBLY-identical; if [[ $extra_task != bench ]]; then exit; fi; fi
    diff -u old/wait.asm new/wait.asm | grep '^@@' || true
    if [[ $extra_task == inspect ]]; then
        for file in old new; do
            objdump -drC "$file/wait.o" > "$file/decoded"
        done
        python3 - <<'PY'
from pathlib import Path
import difflib,re
for name in ('velc_wait::normal::finish','__pthread_mutex_unlock','mtx_unlock','__pthread_cond_timedwait'):
    def body(version):
        text=Path(version,'decoded').read_text(); start=re.search(r'^0+ <'+name+r'>:\n',text,re.M)
        return text[start.end():].split('\n\n',1)[0].splitlines() if start else []
    a,b=body('old'),body('new')
    def branches(lines):
        return [m[1] for l in lines if (m:=re.search(r'^\s*[a-f0-9]+:\s*[a-f0-9][a-f0-9\s]*\t(j\w+|call\w*|b(?:\.\w+)?|bl|cbn?z|tbn?z)\s',l))]
    print(name,'identical' if a==b and a else 'diff',len(a),len(b),'branches',branches(a),branches(b))
    lines=list(difflib.unified_diff(a,b,n=1)); print('\n'.join(lines[:26]))
PY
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
names='__pthread_mutex_unlock mtx_unlock unlock_entry unlock_and_end lock keeps let_go give_back finish unlock unlock_any unlock_answer mutex_unlock unlock_and_stay wait_in_list destroy mtx_destroy pthread_mutex_destroy retire record_end on_take on_release open_mutex'.split()
m.ROWS=[r for r in m.ROWS if r[0]=='wait' and r[1] in ('normal.rs','standalone.rs','mutex_state.rs','cond.rs','c11.rs') and (r[2] in names or r[2] in (None,'const'))]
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
    if [[ $extra_task == inspect ]]; then compare_wait; exit; fi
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
if [[ $extra_task == inspect ]]; then compare_wait; exit; fi
if [[ $extra_task == proofs ]]; then parser; export CARGO_TARGET_DIR=$PWD/target/ledger; python3 tools/ledger/ledger.py --keys wait | grep -E ":(wait_in_list|live|private_cond_wait|shared_cond_wait|__pthread_cond_timedwait|forget|swap_at):" | cut -f1-2; python3 tests/contracts/table.py --show normal.rs:live | head -3; fi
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
