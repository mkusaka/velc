#!/usr/bin/env bash
# Build exactly the object emitted by Verus. Never link an unverified fallback.
set -euo pipefail
source "$(dirname "$0")/env.sh"
cd "$ROOT"
review_start=$(sha256sum verification/reviewed.json | cut -d" " -f1)
python3 verification/boundary.py
test "$(uname -sm)" = 'Linux x86_64'
# A matrix invocation has a private, freshly verified staging tree. CPU
# configuration changes only the PIC core. Reuse the other objects within
# this invocation only, never from an earlier build or a writable cache.
selection=${1:-default}
case "$selection" in
    policies)
        test "${VELC_ALLOCATOR:-pool}" = pool || { echo "policy pair requires pool allocator" >&2; exit 2; }; modes=(default getdelim-musl126 stdio-musl126) ;;
    matrix)
        modes=(default sse2 avx2 getdelim-musl126 stdio-musl126)
        if [[ ${VELC_ALLOCATOR:-pool} != pool ]]; then
            echo 'matrix requires the normal default pool profile' >&2; exit 2
        fi ;;
    getdelim-musl126|stdio-musl126)
        test "${VELC_ALLOCATOR:-pool}" = pool || { echo "$selection requires pool allocator" >&2; exit 2; }; modes=("$selection") ;;
    default|sse2|avx2) modes=("$selection") ;;
    *) echo "unsupported mode: $selection" >&2; exit 2 ;;
esac
mkdir -p target
tmp=$(mktemp -d target/.matrix-XXXXXXXX)
trap 'rm -rf -- "$tmp"' EXIT
stage="$tmp/common"
mkdir "$stage"
# The startup/TLS runtime is deliberately separated from the verified
# memory object. It must never acquire FS ownership inside another libc.
runtime=(--crate-name velc_runtime --crate-type lib --edition 2024 -Cpanic=abort
         -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj
         -D warnings crates/velc-rt/src/standalone.rs)
verus --output-json --compile "${runtime[@]}" -o "$stage/runtime.o" >"$stage/runtime-verification.json"
python3 crates/velc-rt/src/verification_check.py "$stage/runtime-verification.json"
rustc "${runtime[@]}" --extern "vstd=$VERUS_DIR/libvstd.rlib" -L "dependency=$VERUS_DIR" -o "$stage/runtime-rustc.o"
cmp "$stage/runtime.o" "$stage/runtime-rustc.o"
"${CC:-cc}" -c crates/velc-rt/src/crt1.S -o "$stage/crt1.o"
"${CC:-cc}" -DVELC_STATIC_PIE -c crates/velc-rt/src/crt1.S -o "$stage/rcrt1.o"
python3 tools/crates.py --out "$tmp/crates" --verus "$VERUS_DIR"
./tools/static.sh "$stage"
"${CC:-cc}" -c crates/velc-ldso/src/Scrt1_x86_64.S -o "$stage/Scrt1.o"
for mode in "${modes[@]}"; do
    stage="$tmp/$mode"
    mkdir "$stage"
    cp -a "$tmp/common/." "$stage/"
    cfg=()
    case "$mode" in
        sse2)
            cfg+=(--cfg velc_sse2)
            if [[ $selection == matrix ]]; then
                VELC_ALLOCATOR=direct ./tools/static.sh "$stage" allocator-only
            fi ;;
        stdio-musl126) ./tools/static.sh "$stage" stdio-musl126-only ;;
        getdelim-musl126) ./tools/static.sh "$stage" stdio-getdelim-musl126-only ;;
        avx2) cfg+=(--cfg velc_avx2_max) ;;
    esac
    opts=(--crate-name velc --crate-type=lib --emit=obj --edition 2021
          -C codegen-units=1 -C opt-level=3 -C panic=abort -C relocation-model=pic
          -C target-cpu=x86-64 -C force-unwind-tables=no
          "${cfg[@]}" crates/velc-ffi/src/lib.rs)
    verus --output-json --compile "${opts[@]}" -o "$stage/verified.o" > "$stage/verification.json"
    python3 verification/check.py "$stage/verification.json"
    # The ordinary compiler, using the identical no_std source with ghost code
    # erased, must emit byte-for-byte the same object as the verification path.
    rustc "${opts[@]}" --extern "vstd=$VERUS_DIR/libvstd.rlib" -L "dependency=$VERUS_DIR" -o "$stage/normal.o"
    cmp "$stage/normal.o" "$stage/verified.o"
    cp "$stage/verified.o" "$stage/velc.o"
    list=$(python3 verification/components.py members)
    read -r -a members <<< "$list"
    (cd "$stage"; ar crsD libvelc.a "${members[@]}")
    # Calls between members reach the definition that was checked against their entry.
    python3 verification/contracts.py --archive "$stage/libvelc.a"
    # The crates that the units will be: docs/structure.md. The profiles have the same names.
    [[ $mode != "${modes[0]}" ]] || python3 tools/structure/map.py check "$stage"
    # What is behind each name is what the table of proofs says.
    if [[ $mode == default ]]; then python3 verification/entries.py x86_64 --check "$stage/libvelc.a" "$stage/ldso.o"; fi
    # Every member must close over the other members without a host runtime.
    echo 'int main(void) { return 0; }' | "${CC:-cc}" -c -x c -ffreestanding -fno-pie -o "$stage/closure-main.o" -
    ld -static -z noexecstack -o "$stage/closure" "$stage/crt1.o" "$stage/closure-main.o" --whole-archive "$stage/libvelc.a" --no-whole-archive
    if readelf -lW "$stage/closure" | grep -E 'INTERP|DYNAMIC'; then exit 1; fi
    "$stage/closure"
    if [[ -n $(nm --undefined-only "$stage/closure") ]]; then
      nm --undefined-only "$stage/closure" >&2
      exit 1
    fi
    # Keep the freestanding interpreter out of the hosted primitive DSO.
    # Only the names of dynamic.list may be interposed; eager RELRO and 0 DT_NEEDED are mandatory.
    # Names that Rust exports between its own objects are not part of the interface.
    echo '{ local: _R*; _ZN*; };' >"$stage/private.map"
    ld -shared -e _dlstart --dynamic-list=crates/velc-ldso/src/dynamic.list -z defs --version-script="$stage/private.map" -z now -z relro -z text -z noexecstack \
       --hash-style=both --build-id=sha1 -Map="$stage/interpreter.map" \
       -o "$stage/libc.so" "$stage/ldso.o" \
       --whole-archive "$stage/libvelc.a" --no-whole-archive
    test -z "$(nm -D --undefined-only "$stage/libc.so")"
    readelf -lWd "$stage/libc.so" >"$stage/interpreter-elf.txt"
    if grep -E 'INTERP|NEEDED|TEXTREL|JMPREL|\(RELR\)' "$stage/interpreter-elf.txt"; then
        echo "unexpected interpreter dependency or relocation format" >&2
        exit 1
    fi
    readelf -Wr "$stage/libc.so" >"$stage/interpreter-rela.txt"
    awk '/R_X86/ && $3!="R_X86_64_RELATIVE" && $3!="R_X86_64_GLOB_DAT" {exit 1}' "$stage/interpreter-rela.txt"
    grep -Eq 'R_X86_64_GLOB_DAT .* __environ ' "$stage/interpreter-rela.txt"
    python3 verification/coverage.py "$stage"
    "${CC:-cc}" -c tools/hosted-fnmatch.S -o "$stage/hosted-fnmatch.o"
    ld -shared -Bsymbolic-functions -z noexecstack -z defs -z now -z relro --build-id=sha1 \
        -o "$stage/libvelc.so" "$stage/velc.o" "$stage/hosted-fnmatch.o"
    test -z "$(nm --undefined-only "$stage/velc.o")"
    test -z "$(nm -D --undefined-only "$stage/libvelc.so")"
    if readelf -dW "$stage/libvelc.so" | grep -F '(NEEDED)'; then
      echo 'Unexpected runtime dependency' >&2; exit 1
    fi
    objdump -drw "$stage/libvelc.so" >"$stage/disassembly.txt"
    readelf -Ws "$stage/libvelc.so" >"$stage/symbols.txt"
    list=$(python3 verification/components.py evidence)
    read -r -a files <<< "$list"
    (cd "$stage"; sha256sum "${files[@]}" > SHA256SUMS)
done
# Fail closed if any reviewed source or build profile changed mid-build.
python3 verification/boundary.py
for mode in "${modes[@]}"; do
    stage="$tmp/$mode"
    python3 tools/package_sdk.py record "$stage" "$mode" "$review_start"
    dir=target/$mode
    if [[ $mode == default ]]; then dir=target/velc; fi
    mkdir -p "$dir"
    for f in "$stage"/*; do mv -f "$f" "$dir/"; done
    echo "$mode: Verus-emitted core equals rustc; static, owned-interpreter and hosted leaf outputs separated"

done
