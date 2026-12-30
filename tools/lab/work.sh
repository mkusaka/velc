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
if [[ ! ${PROBE:-} ]]; then
    export PROBE=1
    rc=0; log=$(mktemp)
    bash "$0" "$@" > "$log" 2>&1 || rc=$?
    tail -100 "$log"
    echo "::notice title=verification::$(tail -c 3700 "$log" | sed 's/%/%25/g' | awk '{printf "%s%%0A",$0}')"
    exit "$rc"
fi
read_keys() (
    export CARGO_TARGET_DIR=$PWD/target/ledger
    parser
    python3 tools/ledger/ledger.py --keys wait | grep -E 'normal.rs:(live|swap_at|wait_for)|standalone.rs:pthread_mutex_destroy' | cut -f1-2
    python3 tests/contracts/table.py --show normal.rs:live normal.rs:swap_at | grep -A2 '^crates/velc-wait/src' 
)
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
    if [[ $(uname -m) == x86_64 ]] && ! cmp -s old/wait.o new/wait.o; then
        echo "$old_patch" | base64 -d | gzip -d | git apply
        cp crates/velc-wait/src/normal.rs orig
        for i in 1 2 3 4 5 6; do
            python3 - "$i" <<'PY'
from pathlib import Path
import sys
p=Path('crates/velc-wait/src/normal.rs'); text=Path('orig').read_text(); a=text.index('    if m.kind == 0 {\n        proof { private_normal(m); }',text.index('fn unlock_entry(')); b=text.index('        let (code, Tracked(_rest))',a); c=text.index('    } else {\n        let m',b); d=text.index('    }\n}',c); i=int(sys.argv[1]); other=text[c+13:d]; other=other.replace('        finish(Slow::Other(m, Tracked(right)), Tracked(body)).0','        return finish(Slow::Other(m, Tracked(right)), Tracked(body)).0;'); first=text[a:b]; wake=text[b:c]; end=text[c:]
if i in (1,2,3):
    wake='''        let Some(at) = wake else { assert(share.id() == me && has(share, inv, nothing())); return 0; };
        let (code, Tracked(_rest)) = finish(Slow::Wake(at, Tracked(inv), Tracked(share)), Tracked(body));
        assert(_rest is Some && _rest->0.id() == me && has(_rest->0, inv, nothing()));
        code
'''
if i in (2,3,4,5):
    first='    if m.kind != 0 {\n'+other+'    }\n'+first.split('\n',1)[1]; end=text[d+6:]
text=text[:a]+first+wake+end
if i in (3,5,6): text=text.replace('        let m = vstd::raw_ptr::ptr_ref(p, Tracked(other.tracked_unwrap()));','')
p.write_text(text)
PY
            rustc --crate-name velc_wait --crate-type lib --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 -Cmetadata=velc --emit obj -D warnings "${plain[@]}" --extern "vstd=$v/libvstd.rlib" -L "dependency=$v" -o "$i.o" crates/velc-wait/src/standalone.rs
            sha256sum "$i.o"
        done
        return 1
    fi
    diff -u old/wait.asm new/wait.asm | head -55
    echo DISASSEMBLY-identical
    cmp old/wait.o new/wait.o; echo OBJECT-identical
)
run_orders() {
    python3 verification/writes.py --wrong
    python3 - --verus "$1" --out "$2/orders" --jobs 3 <<'PY'
import sys
sys.path.insert(0, 'verification')
import orders as o
o.TESTS = {k:v for k,v in o.TESTS.items() if k in ('mutex2','mutex3','borrowed2','retire2','cond2','again_mutex2')}
o.ROWS = [r for r in o.ROWS if r[0] == o.NORMAL]
print(o.TESTS, [x[1] for x in o.ROWS])
sys.exit(o.main())
PY
}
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
        if ((code==0)); then compare_wait; fi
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
    bash tools/work-static.sh target/work all "$@"; read_keys; compare_wait ;;
mutants) python3 verification/mutants.py --jobs "$jobs" "$@" ;;
suites)
    build
    pattern=$(IFS='|'; echo "$*")
    python3 tools/lab/commands.py . "target/work.json" 2 "$pattern" ;;
script) parser; bash -euo pipefail -c "$*" ;;
command) parser; build; MUSL=$MUSL_PREFIX SDK=$ROOT/target/velc bash -euo pipefail -c "$*" ;;
*) unknown ;;
esac
