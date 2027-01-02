#!/usr/bin/env bash
# Build this tree for AArch64 and run every comparison with musl.
# usage: check.sh WORK REFS VERUS [GROUP...]
# WORK   new or earlier work directory: objs, sdk and one log per suite
# REFS   directory made by refs.sh
# VERUS  directory with verus, z3 and libvstd.rlib of the pinned release
# Groups: build verify mutants bounded contracts abi base threads stdio fuzz upstream math project apps.
# CONTRACTS has more options for the group contracts, such as "--times 20 --seed 7".
# Suites of one group run together, groups one after the other, because some
# suites have time limits. The last lines name every failed suite.
set -uo pipefail
test "$(uname -sm)" = 'Linux aarch64' || { echo 'needs native AArch64 Linux' >&2; exit 2; }
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." || exit 2
mkdir -p "$1" || exit 2
work=$(realpath -- "$1") refs=$(realpath -- "$2") verus=$(realpath -- "$3")
shift 3
(($#)) || set -- build verify mutants bounded contracts abi base threads stdio fuzz upstream math project apps
export PYTHONDONTWRITEBYTECODE=1 VERUS_Z3_PATH=$verus/z3
musl=$refs/musl-prefix lib=$work/sdk/lib t=tests/aarch64 jobs=${JOBS:-$(nproc)}
log=$work/log
mkdir -p "$log" "$work/tmp" || exit 2
# Some tests need setgid files, which /tmp may not allow.
export TMPDIR=$work/tmp
rm -f "$log"/*.failed || exit 2
failed=0
pids=()
background() {
    "$@" &
    pids+=("$!")
}
join() {
    local pid
    ((${#pids[@]})) || return 0
    for pid in "${pids[@]}"; do wait "$pid" || failed=1; done
    pids=()
}
suite() { # NAME COMMAND...
    local name=$1 start=$SECONDS code=0 last=
    shift
    # Check the log writer even if the command ignores write errors.
    "$@" 2>&1 | cat >"$log/$name.log" || code=$?
    if ((code)); then
        failed=1
        echo "$code" >"$log/$name.failed" || return 1
    fi
    if [[ -f $log/$name.log ]]; then last=$(tail -n 1 "$log/$name.log" | cut -c1-220); fi
    printf '%-20s exit %d, %d s: %s\n' "$name" "$code" $((SECONDS - start)) "$last"
    return "$code"
}
paired() { # SUITE [OPTION...]
    local name=$1
    shift
    suite "$name" python3 "$t/$name/run.py" --musl "$musl" --velc "$lib" --out "$log/$name.json" "$@"
}
upstream() {
    suite "upstream-$1" python3 $t/upstream/run.py --mode "$1" --tree "$refs/libc-test" --musl "$musl/lib" \
        --include "$musl/include" --velc "$lib" --out "$log/upstream-$1.json" --jobs $((jobs / 2 + 1))
}
app() {
    suite "$1-$2" python3 $t/apps/run.py --sources "$refs/apps" --musl "$musl" --velc "$lib" \
        --out "$work/apps" --mode "$2" --jobs 1 "$1"
}
# CI shares one library between all consumers and balances the independent proof suites.
groups=()
for group; do
    case $group in
        build) groups+=(library audit) ;;
        verify) groups+=(maps border proofs) ;;
        *) groups+=("$group") ;;
    esac
done
for group in "${groups[@]}"; do
    echo "== $group"
    case $group in
    library)
        suite build python3 tools/aarch64/build.py --out "$work/objs" --verus "$verus" --jobs "$jobs" || exit 1
        suite sdk python3 tools/aarch64/sdk.py --objects "$work/objs" --prefix "$work/sdk" || exit 1 ;;
    audit)
        suite lint python3 tools/aarch64/build.py --lint --out "$work/lint" --verus "$verus" --jobs "$jobs"
        suite linked python3 verification/contracts.py --archive "$lib/libc.a"
        suite names python3 verification/entries.py aarch64 --check "$work"/objs/*.o
        suite archive-same python3 tools/archive_check.py "$work/objs" "$lib/libc.a"
        suite archive-wrong python3 tests/archive/wrong.py "$work/objs" "$lib/libc.a"
        suite early sh -c 'python3 tools/early.py "$1" && python3 tools/early.py "$1" --wrong' early "$work/objs"
        suite hooks sh -c 'python3 tests/archive/hooks.py "$@" && python3 tests/archive/hooks.py --wrong "$@"' hooks "$work/objs" "$lib"
        suite needs sh -c 'python3 tests/archive/needs.py "$@" && python3 tests/archive/needs.py --wrong "$@"' needs "$musl" "$work/objs" "$lib"
        suite foreign python3 tests/archive/foreign.py "$lib"
        suite relink bash tests/archive/relink.sh "$musl" "$lib"
        suite size python3 tests/archive/size.py "$musl" "$lib"
        suite acquires sh -c 'python3 verification/acquires.py --test && python3 verification/acquires.py --archive "$1"' acquires "$lib/libc.a"
        sha256sum "$lib/libc.a" "$lib/libc.so" || failed=1 ;;
    maps)
        # Offline: refs.sh fetched the crates of its parser.
        suite ledger env CARGO_NET_OFFLINE=true CARGO_TARGET_DIR="$work/ledger" sh -c 'python3 tools/ledger/ledger.py --check && python3 tools/ledger/test.py && python3 tests/contracts/test_table.py && python3 tests/contracts/table.py --check'
        # The same places as rustc finds, with its own parser.
        suite crosscheck env CARGO_NET_OFFLINE=true CARGO_TARGET_DIR="$work/ledger" sh -c 'rm -f "$1/found.json"; python3 tools/ledger/ledger.py --check --json "$1/rows.json" >/dev/null &&
            python3 tools/ledger/crosscheck.py "$1/rows.json" "$2" "$(uname -m)" "$1/found.json" "$3"' crosscheck "$work/ledger" "$verus" "$jobs"
        suite core-report python3 verification/test_check.py
        suite source-gate python3 verification/static.py --test
        suite record python3 verification/record.py
        suite writes python3 verification/writes.py --wrong
        suite atomics python3 verification/atomics.py --wrong
        suite structure env CARGO_NET_OFFLINE=true CARGO_TARGET_DIR="$work/ledger" python3 tools/structure/map.py check "$work/objs"
        suite entries env CARGO_NET_OFFLINE=true CARGO_TARGET_DIR="$work/ledger" sh -c 'python3 verification/contracts.py --check && python3 verification/contracts.py --wrong'
        suite proof-map env CARGO_NET_OFFLINE=true CARGO_TARGET_DIR="$work/ledger" sh -c 'python3 verification/proof_map.py --check && python3 verification/proof_map.py --test'
        suite mutation env CARGO_NET_OFFLINE=true CARGO_TARGET_DIR="$work/ledger" sh -c 'python3 verification/mutants.py --test && python3 verification/mutation.py test --verus "$1" --work "$2"' mutation "$verus" "$work/mutation-test" ;;
    border)
        suite crates-border python3 tests/crates/run.py "$work/crates-border" "$verus" ;;
    proofs)
        suite memory sh -c 'python3 verification/weak/litmus.py && python3 verification/weak/view/check.py --verus "$1"' memory "$verus"
        suite verify python3 tools/aarch64/verify.py --out "$work/verify" --verus "$verus" --jobs $((jobs / 2 + 1))
        suite liveness python3 verification/liveness.py --verus "$verus" --tla "$refs/verus-tla" --out "$work/liveness"
        suite orders python3 verification/orders.py --verus "$verus" --out "$work/orders" --jobs $((jobs / 2 + 1))
        suite shuttle python3 verification/orders.py --shuttle --verus "$verus" --out "$work/shuttle" --jobs 4 ;;
    mutants) suite mutants python3 verification/mutants.py --verus "$verus" --jobs "$jobs" ;; # MUTANTS=K/N for a part
    bounded)
        part=()
        if [[ -n ${BOUNDED_SHARD:-} ]]; then part=(--shard "$BOUNDED_SHARD"); fi
        suite bounded python3 verification/bounded.py --arch aarch64 --kani "$refs/kani" --vstd "$refs/verus/source/vstd" --out "$work/bounded" --jobs $((jobs / 2 + 1)) "${part[@]}" ;;
    contracts)
        suite contracts python3 tests/contracts/run.py --verus "$verus" --lib "$lib" --out "$work/contracts" --jobs "$jobs" ${CONTRACTS:-}
        suite contracts-wrong python3 tests/contracts/run.py --wrong --verus "$verus" --lib "$lib" --out "$work/contracts-wrong" --jobs "$jobs" ;;
    abi)
        background suite headers python3 $t/abi/headers.py --musl "$musl/include" --velc "$work/sdk/include" --out "$log/headers.json" --jobs $((jobs / 2 + 1))
        background suite header-list bash tests/sdk/header-list.sh "$musl/include" "$work/sdk/include"
        background suite dynsym python3 $t/abi/dynsym.py --musl "$musl/lib/libc.so" --velc "$lib/libc.so"
        background paired archive
        background suite archive-split bash tests/archive-split/check.sh
        background suite malloc-names python3 tests/malloc-names/run.py --musl "$musl" --velc "$lib" --out "$work/malloc-names"
        background suite namespace python3 tests/namespace/own.py --musl "$musl" --velc "$lib" --out "$log/namespace.json"
        suite driver bash $t/driver/check.sh "$work/sdk" ;;
    base)
        # Run the timing-sensitive cases before starting any parallel suites.
        suite musl-bugs bash tests/musl-bugs/check.sh "$work/sdk/bin/velc-cc" "$musl"
        background suite paths python3 $t/paths/run.py --musl "$musl" --velc "$lib"
        background suite pie python3 tests/pie/tags.py --musl "$musl" --velc "$lib"
        background suite frames bash tests/frames.sh "$lib" "$musl"
        for name in gaps timezone locale process regex memstr; do background paired "$name"; done
        paired dns ;;
    threads)
        suite startup-record bash tests/startup-record/check.sh "$lib" "$musl"
        suite threads python3 $t/threads/run.py --musl "$musl" --velc "$lib" --out "$work/threads"
        suite protocol-replay python3 tests/protocol/replay.py "$musl" "$lib"
        suite condition-trace python3 tests/protocol/condition-trace.py "$musl" "$lib"
        suite dynamic python3 $t/dynamic/run.py --musl "$musl" --velc "$lib" --out "$work/dynamic"
        suite crafted python3 -B tests/loader/crafted.py --cc "$musl/bin/musl-gcc" --musl "$musl/lib/libc.so" --velc "$lib/libc.so"
        suite mutation-relink python3 verification/mutation.py relink --verus "$verus" --work "$work/mutation-relink" --objects "$work/objs" --sdk "$work/sdk" --musl "$musl" ;;
    stdio)
        paired stdio
        paired scan
        suite fmtfp python3 $t/fmtfp/run.py --musl "$musl" --velc "$work/sdk" --out "$log/fmtfp.json"
        suite strtonum python3 $t/strtonum/run.py --musl "$musl" --velc "$work/sdk" --out "$log/strtonum.json" ;;
    fuzz)
        # The saved inputs, with the library as it is and with the instrumented units.
        suite fuzz-lists python3 tests/fuzz/run.py check
        fuzz=(--musl "$musl" --velc "$lib" --verus "$verus" --work "$work/fuzz")
        suite fuzz-replay python3 tests/fuzz/run.py replay --shipped "${fuzz[@]}"
        suite fuzz-instrumented python3 tests/fuzz/run.py replay --jobs "$jobs" "${fuzz[@]}" ;;
    upstream) upstream static; upstream dynamic ;;
    math)
        background suite quad env VERUS="$verus" sh $t/quad/run.sh "$musl" "$work/objs" "$work/quad"
        background suite edges python3 tests/math-edges/run.py --musl "$musl" --velc "$lib"
        suite math python3 $t/math/compare.py --musl "$musl" --objects "$work/objs" --out "$work/math" ;;
    project)
        for mode in static static-pie dynamic; do
            suite "project-$mode" python3 $t/project/run.py --musl "$musl" --velc "$work/sdk" --mode $mode --out "$log/project-$mode.json"
        done ;;
    apps)
        suite app-replay python3 -B $t/apps/test_run.py
        background app lua static; background app lua dynamic; background app make static; join
        background app make dynamic; background app sqlite static; background app sqlite dynamic; join
        background app busybox static; background app busybox dynamic ;;
    *) echo "unknown group $group" >&2; exit 2 ;;
    esac
    join
done
if ((failed)); then
    echo 'suite failure; see logs:' "$log" >&2
    for marker in "$log"/*.failed; do [[ ! -e $marker ]] || echo "failed: ${marker##*/}"; done
    exit 1
fi
echo 'every suite passed'
