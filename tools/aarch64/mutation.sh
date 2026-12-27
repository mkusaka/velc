#!/usr/bin/env bash
# Build this tree for AArch64 and run verification/mutation.py on it.
# usage: mutation.sh WORK REFS VERUS [OPTION OF "mutation.py run"...]
# The results are in WORK/mutation, one file for each unit.
set -euo pipefail
test "$(uname -sm)" = 'Linux aarch64' || { echo 'needs native AArch64 Linux' >&2; exit 2; }
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.."
mkdir -p "$1/mutation"
work=$(realpath -- "$1") refs=$(realpath -- "$2") verus=$(realpath -- "$3")
shift 3
# A new branch, or a history that was rewritten, has no revision before it. Then
# the changes since main count, and on main itself those of the last commit.
options=()
while (($#)); do
    if [[ $1 == --changed ]] && ! git cat-file -e "$2^{commit}" 2>/dev/null; then
        base=$(git merge-base HEAD origin/main 2>/dev/null || true)
        if [[ -z $base || $base == "$(git rev-parse HEAD)" ]]; then base=HEAD^; fi
        options+=("$1" "$base")
        shift 2
    else
        options+=("$1")
        shift
    fi
done
export PYTHONDONTWRITEBYTECODE=1 VERUS_Z3_PATH=$verus/z3
# refs.sh fetched the crates of the parser.
export CARGO_NET_OFFLINE=true CARGO_TARGET_DIR=$work/mutation-tool
jobs=${JOBS:-$(nproc)}
python3 tools/aarch64/build.py --out "$work/objs" --verus "$verus" --jobs "$jobs"
rm -rf "$work/sdk"
python3 tools/aarch64/sdk.py --objects "$work/objs" --prefix "$work/sdk"
python3 verification/mutation.py run --verus "$verus" --work "$work/mutation" --objects "$work/objs" \
    --sdk "$work/sdk" --musl "$refs/musl-prefix" --jobs "$jobs" "${options[@]}"
