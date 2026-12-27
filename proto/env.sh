# Source this. OUT, TOOLS (verus, z3, libvstd.rlib) and MACHINE for both kinds of machine.
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
MACHINE=$(uname -m)
if [[ $MACHINE == aarch64 ]]; then
    TOOLS=${VERUS:?} MUSL_LIB=$REFS/musl-prefix OUT=${WORK:?}/proto
else
    source tools/env.sh
    TOOLS=$VERUS_DIR MUSL_LIB=$MUSL_PREFIX OUT=$ROOT/target/proto
fi
export RUSTC_BOOTSTRAP=0 PYTHONDONTWRITEBYTECODE=1
mkdir -p "$OUT"
