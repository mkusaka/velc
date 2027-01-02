#!/usr/bin/env bash
# Compare the core and the crates it imports at BASE and HEAD with native release flags.
set -euo pipefail
base=${1:?expected a baseline commit SHA}
shift
[[ $base =~ ^([0-9a-f]{40}|[0-9a-f]{64})$ ]] || exit 2
units=("$@")
for unit in "${units[@]}"; do
    case $unit in accounts|confquery|cpuclock|filexfer|fsmeta|identity|inotify|intparse|makeshim|memadvice|net|posix|posixmq|spawn|thread|thread_meta|vector|wctype|xattr) ;; *) exit 2 ;; esac
done
case $(uname -sm) in
    'Linux x86_64') source tools/env.sh; expected=(default.o sse2.o avx2.o) ;;
    'Linux aarch64') VERUS=$(realpath -- "${VERUS:?}"); expected=(core.o) ;;
    *) echo 'needs native Linux' >&2; exit 2 ;;
esac
for unit in "${units[@]}"; do expected+=("$unit.o"); done
git cat-file -e "$base^{commit}" 2>/dev/null || git fetch --no-tags --depth=1 origin "$base"
pair=$(mktemp -d)
trap 'rm -rf -- "$pair"' EXIT
mkdir "$pair/base"
git archive "$base" | tar -x -C "$pair/base"

compile() (
    cd "$1"
    local out=$2
    if [[ $(uname -m) == aarch64 ]]; then
        python3 tools/aarch64/build.py --out "$out" --verus "$VERUS" core "${units[@]}"
    else
        local -a imports
        local -a below=(python3 tools/crates.py --plain --out "$out/crates" --verus "$VERUS_DIR")
        mkdir -p "$out"
        "${below[@]}"
        "${below[@]}" --objects "$out"
        mapfile -t imports < <("${below[@]}" --imports rustc) && wait $!
        for unit in "${units[@]}"; do
            local crate=$unit
            case $unit in net) crate=net_unit ;; thread) crate=thread_unit ;; esac
            rustc "${imports[@]}" --extern "vstd=$VERUS_DIR/libvstd.rlib" -L "dependency=$VERUS_DIR" \
                --crate-name "velc_$crate" --crate-type=lib --emit=obj --edition 2024 \
                -Ccodegen-units=1 -Cmetadata=velc -Copt-level=3 -Cpanic=abort -Crelocation-model=pic \
                -Dwarnings "crates/velc-$crate/src/standalone.rs" -o "$out/$unit.o"
        done
        for mode in default sse2 avx2; do
            local -a cfg=()
            case $mode in
                sse2) cfg+=(--cfg velc_sse2) ;;
                avx2) cfg+=(--cfg velc_avx2_max) ;;
            esac
            rustc "${imports[@]}" --extern "vstd=$VERUS_DIR/libvstd.rlib" -L "dependency=$VERUS_DIR" \
                --crate-name velc --crate-type=lib --emit=obj --edition 2021 \
                -Ccodegen-units=1 -Cmetadata=velc -Copt-level=3 -Cpanic=abort -Crelocation-model=pic \
                -Ctarget-cpu=x86-64 -Cforce-unwind-tables=no "${cfg[@]}" crates/velc-ffi/src/lib.rs -o "$out/$mode.o"
        done
    fi
)
compile "$pair/base" "$pair/before"
compile "$PWD" "$pair/after"
for name in "${expected[@]}" velc_bytes.o velc_math.o velc_c.o; do
    for side in before after; do
        [[ -s $pair/$side/$name ]] || { echo "missing $side object: $name" >&2; exit 1; }
    done
done
failed=0
for object in "$pair/after/"*.o; do
    name=${object##*/}
    if cmp "$pair/before/$name" "$object"; then
        printf 'Identical %s: ' "$name"
        sha256sum "$object" | cut -d' ' -f1
    else
        diff -u <(objdump -drw "$pair/before/$name" | tail -n +4) <(objdump -drw "$object" | tail -n +4) | head -40 || true
        failed=1
    fi
done
exit "$failed"
