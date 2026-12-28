#!/usr/bin/env bash
# Freestanding components and a separate interpreter-only object. Keep their verification reports separate
# from the DSO and the separately checked initial-thread startup runtime.
set -euo pipefail
source "$(dirname "$0")/env.sh"
cd "$ROOT"
stage=${1:?staging directory required}
deps=(--extern "vstd=$VERUS_DIR/libvstd.rlib" -L "dependency=$VERUS_DIR")
flags=(--crate-type lib --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 -Cmetadata=velc --emit obj -D warnings)
list=$(python3 verification/components.py modules)
read -r -a modules <<< "$list"
case "${2:-all}" in
    all) modules+=(ldso) ;;
    allocator-only) modules=(alloc) ;;
    pleval-only) modules=(pleval) ;;
    *) echo "unknown static selection" >&2; exit 2 ;;
esac
# The crates that the units import, from build.sh or made here.
if [[ -z ${VELC_CRATES:-} ]]; then
    VELC_CRATES=$stage/crates
    python3 tools/crates.py --out "$VELC_CRATES" --verus "$VERUS_DIR"
fi
crates=(python3 tools/crates.py --out "$VELC_CRATES" --verus "$VERUS_DIR")
mapfile -t proved < <("${crates[@]}" --imports verus) && wait $!
mapfile -t plain < <("${crates[@]}" --imports rustc) && wait $!
# Every worker owns exactly one component's paths. Wait for *all* jobs in a
# batch, in manifest order, before either publishing or discarding the stage.
jobs=${VELC_VERIFY_JOBS:-3}
if [[ ! $jobs =~ ^[1-4]$ ]]; then echo "expected VELC_VERIFY_JOBS=1..4" >&2; exit 2; fi

build_one() {
    local module=$1 path unit
    local -a cfg opts
    path="crates/velc-$module/src/standalone.rs"
    unit=$module
    cfg=()
    if [[ $module == alloc ]]; then
        unit=allocator
        case "${VELC_ALLOCATOR:-pool}" in
            pool) ;;
            direct) cfg+=(--cfg velc_mmap_only) ;;
            *) echo 'expected VELC_ALLOCATOR=direct or pool' >&2; exit 2;;
        esac
    fi
    opts=(--crate-name "velc_$module" "${flags[@]}" "${cfg[@]}" "$path")
    rustfmt --edition 2024 --check "$path"
    clippy-driver "${opts[@]}" "${plain[@]}" "${deps[@]}" -o "$stage/lint-$unit.o"
    local -a verify_mode=()
    if [[ $module == pleval ]]; then verify_mode+=(--no-cheating); fi
    verus "${verify_mode[@]}" --output-json --compile "${proved[@]}" "${opts[@]}" -o "$stage/$unit.o" >"$stage/$unit-verification.json"
    python3 verification/static.py "$module" "$stage/$unit-verification.json"
    rustc "${opts[@]}" "${plain[@]}" "${deps[@]}" -o "$stage/$unit-rustc.o"
    cmp "$stage/$unit.o" "$stage/$unit-rustc.o"
}
for ((first=0; first<${#modules[@]}; first+=jobs)); do
    pids=()
    inputs=()
    for module in "${modules[@]:first:jobs}"; do
        build_one "$module" >"$stage/$module.verify.log" 2>&1 &
        pids+=("$!")
        inputs+=("$module")
    done
    failed=0
    for i in "${!pids[@]}"; do
        if ! wait "${pids[i]}"; then failed=1; fi
        cat "$stage/${inputs[i]}.verify.log"
    done
    if ((failed)); then exit 1; fi
done
# Nothing below the units changed while they were compiled.
"${crates[@]}" --imports verus >/dev/null
"${crates[@]}" --imports rustc >/dev/null
