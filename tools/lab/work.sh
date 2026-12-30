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
