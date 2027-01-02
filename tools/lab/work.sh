#!/usr/bin/env bash
# work.sh TASK [NAME...]: one part of the checks on the processor of this machine, for work in progress.
# A pass here is no evidence for a release; ci.yml runs everything before a change goes to main.
#
#   verify UNIT...     prove and lint the units, and compare the objects of Verus and rustc
#   mutants UNIT...    the wrong versions of the units; MUTANTS=K/N for a part
#   bounded HARNESS... Kani (native Linux) via the work workflow
#   orders TEST...     the weak memory search with Loom (AArch64)
#   shuttle TEST...    longer sequentially consistent schedules (AArch64)
#   liveness MODEL... temporal proofs and their wrong versions (AArch64)
#   contracts NAME...  the trusted functions against their contracts (AArch64)
#   asm                check emitted machine code on freshly built artifacts
#   suites GROUP...    AArch64: groups of tools/aarch64/check.sh
#                      x86-64: the commands of make check that match one of these patterns
#   suites core-object-pair BASE  compare core objects at BASE and HEAD on the native CPU
#   suites static-fixtures NAME...  x86-64: run named groups of tests/static.sh
#   suites static-survey           report native file-backed bytes in two static layouts
#   suites static-attribution     add input-member and symbol attribution to the survey
#   suites regex-pair BASE [wctype] compare regex and optionally the full Unicode oracle
#   suites iconv-pair BASE        compare iconv behavior and speed with BASE
#   suites timezone-pair BASE     compare timezone behavior and speed with BASE
#   suites locale-pair BASE       compare locale behavior and speed with BASE
#   suites resolver-pair BASE     compare resolver behavior and speed with BASE
#   suites scan-real-pair BASE    compare floating-input behavior and speed with BASE
#   script COMMAND     a command with the tools but without a library, such as tests/syncfs/negative.sh
#   command COMMAND    a command after a build, with MUSL and SDK set
#
# No name means all. The x86-64 library of "suites", "asm" and "command" is built without proofs.
# AArch64 needs WORK, REFS and VERUS as tools/aarch64/check.sh does. On x86-64 run it with ci-x86.sh.
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.."
task=${1:?TASK}
shift
jobs=${JOBS:-$(nproc)}
export PYTHONDONTWRITEBYTECODE=1 VELC_VERIFY_JOBS=${VELC_VERIFY_JOBS:-4}
unknown() { echo "no task $task on $(uname -m)" >&2; exit 2; }
# Integrators commit the derived tables. The work assembly inventory needs
# current line numbers even when it runs before integration.
assembly_ledger() {
    python3 tests/contracts/table.py
    python3 tools/ledger/ledger.py
}

static_survey() {
    local kind=$1 musl=$2 lib=$3
    local -a flags=()
    shift 3
    if [[ $kind == static-attribution ]]; then flags+=(--attribution); fi
    exec python3 tests/archive/survey.py "${flags[@]}" "$musl" "$lib" "$@"
}

if [[ $task == suites ]]; then
    case ${1:-} in
        core-object-pair) exec bash tools/lab/core-object-pair.sh "${@:2}" ;;
        regex-pair) exec bash tools/lab/regex-pair.sh "${@:2}" ;;
        iconv-pair) exec bash tools/lab/iconv-pair.sh "${@:2}" ;;
        timezone-pair) exec bash tools/lab/timezone-pair.sh "${@:2}" ;;
        locale-pair) exec bash tools/lab/locale-pair.sh "${@:2}" ;;
        resolver-pair) exec bash tools/lab/resolver-pair.sh "${@:2}" ;;
        scan-real-pair) exec bash tools/lab/scan-real-pair.sh "${@:2}" ;;
    esac
fi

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
        exit "$code" ;;
    mutants) python3 verification/mutants.py --verus "$verus" --jobs "$jobs" "$@" ;;
    bounded)
        python3 verification/bounded.py --arch aarch64 --kani "$REFS/kani" --vstd "$REFS/verus/source/vstd" --out "$out/bounded" \
            --jobs $((jobs / 2 + 1)) "$@" ;;
    orders|shuttle)
        model=()
        if [[ $task == shuttle ]]; then model=(--shuttle); fi
        python3 verification/orders.py --verus "$verus" --out "$out/$task" --jobs $((jobs / 2 + 1)) "${model[@]}" "$@" ;;
    liveness)
        { time python3 verification/liveness.py --verus "$verus" --tla "$REFS/verus-tla" --out "$out/liveness" --jobs 4 -- "$@"; } \
            2>&1 | tee "$out/log/liveness.log" ;;
    contracts)
        build
        python3 tests/contracts/run.py --verus "$verus" --lib "$SDK/lib" --out "$out/contracts" --jobs "$jobs" "$@" ;;
    asm)
        (($# == 0)) || unknown
        tools/aarch64/check.sh "$out" "$REFS" "$verus" library
        assembly_ledger
        time -p bash verification/asm/check.sh aarch64 "$SDK/lib" "$VERUS_Z3_PATH" ;;
    suites)
        if [[ ${1:-} == static-survey || ${1:-} == static-attribution ]]; then
            tools/aarch64/check.sh "$out" "$REFS" "$verus" library
            static_survey "$1" "$MUSL" "$SDK/lib" "${@:2}"
        fi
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
    exec bash tools/work-static.sh target/work all "$@" ;;
mutants) python3 verification/mutants.py --jobs "$jobs" "$@" ;;
asm)
    (($# == 0)) || unknown
    parser
    MODE=matrix build
    assembly_ledger
    time -p bash verification/asm/check.sh x86_64 target "$VERUS_DIR/z3" ;;
suites)
    if [[ ${1:-} == static-survey || ${1:-} == static-attribution ]]; then
        MODE=default build
        static_survey "$1" "$MUSL_PREFIX" target/velc "${@:2}"
    fi
    build
    if [[ ${1:-} == static-fixtures ]]; then
        shift
        (($#)) || unknown
        for group; do bash tests/static.sh target/velc pool "$group"; done
        exit
    fi
    pattern=$(IFS='|'; echo "$*")
    python3 tools/lab/commands.py . "target/work.json" 2 "$pattern" ;;
script) parser; bash -euo pipefail -c "$*" ;;
command) parser; build; MUSL=$MUSL_PREFIX SDK=$ROOT/target/velc bash -euo pipefail -c "$*" ;;
*) unknown ;;
esac
