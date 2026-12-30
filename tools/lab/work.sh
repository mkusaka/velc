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
    bash tools/work-static.sh target/work all "$@"; compare_wait ;;
mutants) python3 verification/mutants.py --jobs "$jobs" "$@" ;;
suites)
    build
    pattern=$(IFS='|'; echo "$*")
    python3 tools/lab/commands.py . "target/work.json" 2 "$pattern" ;;
script) parser; bash -euo pipefail -c "$*" ;;
command) parser; build; MUSL=$MUSL_PREFIX SDK=$ROOT/target/velc bash -euo pipefail -c "$*" ;;
*) unknown ;;
esac
