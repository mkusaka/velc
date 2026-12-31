#!/usr/bin/env bash
# Build exactly the object emitted by Verus. Never link an unverified fallback.
set -euo pipefail
source "$(dirname "$0")/env.sh"
cd "$ROOT"
review_start=$(sha256sum verification/reviewed.json | cut -d" " -f1)
python3 verification/boundary.py
python3 verification/static.py --makers
python3 -B verification/real-math/sources.py
test "$(uname -sm)" = 'Linux x86_64'
# A matrix invocation has a private, freshly verified staging tree. sse2 and avx2
# change only the PIC core, direct only the allocator. Reuse the other objects within
# this invocation only, never from an earlier build or a writable cache.
selection=${1:-default}
case "$selection" in
    matrix)
        modes=(default sse2 avx2 direct) ;;
    default|sse2|avx2|direct) modes=("$selection") ;;
    *) echo "unsupported mode: $selection" >&2; exit 2 ;;
esac
if [[ ${VELC_ALLOCATOR:-pool} != pool ]]; then echo 'the allocator without a pool is the mode direct' >&2; exit 2; fi
mkdir -p target
tmp=$(mktemp -d target/.matrix-XXXXXXXX)
trap 'rm -rf -- "$tmp"' EXIT
stage="$tmp/common"
mkdir "$stage"
# The crates that the units import. Each unit asks for them again, and gets nothing that is not proved as it is now.
export VELC_CRATES=$tmp/crates
crates=(python3 tools/crates.py --out "$VELC_CRATES" --verus "$VERUS_DIR")
"${crates[@]}"
# The startup/TLS runtime is deliberately separated from the verified
# memory object. It must never acquire FS ownership inside another libc.
runtime=(--crate-name velc_runtime --crate-type lib --edition 2024 -Cpanic=abort
         -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 -Cmetadata=velc --emit obj
         -D warnings crates/velc-rt/src/standalone.rs)
mapfile -t proved < <("${crates[@]}" --imports verus) && wait $!
mapfile -t plain < <("${crates[@]}" --imports rustc) && wait $!
verus --output-json --compile "${proved[@]}" "${runtime[@]}" -o "$stage/runtime.o" >"$stage/runtime-verification.json"
python3 crates/velc-rt/src/verification_check.py "$stage/runtime-verification.json"
rustc "${plain[@]}" "${runtime[@]}" --extern "vstd=$VERUS_DIR/libvstd.rlib" -L "dependency=$VERUS_DIR" -o "$stage/runtime-rustc.o"
cmp "$stage/runtime.o" "$stage/runtime-rustc.o"
"${CC:-cc}" -c crates/velc-boot/src/crt1.S -o "$stage/crt1.o"
"${CC:-cc}" -DVELC_STATIC_PIE -c crates/velc-boot/src/crt1.S -o "$stage/rcrt1.o"
./tools/static.sh "$stage"
"${CC:-cc}" -c crates/velc-boot/src/Scrt1_x86_64.S -o "$stage/Scrt1.o"
for mode in "${modes[@]}"; do
    stage="$tmp/$mode"
    mkdir "$stage"
    cp -a "$tmp/common/." "$stage/"
    cfg=()
    case "$mode" in
        sse2) cfg+=(--cfg velc_sse2) ;;
        avx2) cfg+=(--cfg velc_avx2_max) ;;
    esac
    opts=(--crate-name velc --crate-type=lib --emit=obj --edition 2021
          -C codegen-units=1 -C metadata=velc -C opt-level=3 -C panic=abort -C relocation-model=pic
          -C target-cpu=x86-64 -C force-unwind-tables=no
          "${cfg[@]}" crates/velc-ffi/src/lib.rs)
    verus --output-json --compile "${proved[@]}" "${opts[@]}" -o "$stage/verified.o" > "$stage/verification.json"
    python3 verification/check.py "$stage/verification.json"
    # The ordinary compiler, using the identical no_std source with ghost code
    # erased, must emit byte-for-byte the same object as the verification path.
    rustc "${plain[@]}" "${opts[@]}" --extern "vstd=$VERUS_DIR/libvstd.rlib" -L "dependency=$VERUS_DIR" -o "$stage/normal.o"
    cmp "$stage/normal.o" "$stage/verified.o"
    cp "$stage/verified.o" "$stage/velc.o"
    "${crates[@]}" --imports verus >/dev/null
    "${crates[@]}" --imports rustc >/dev/null
    "${crates[@]}" --objects "$stage"
    if [[ $mode == direct ]]; then
        # The same crates with the allocator that has no pool. No other object may know the difference.
        profile=(python3 tools/crates.py --out "$tmp/direct-crates" --verus "$VERUS_DIR" --cfg velc_mmap_only)
        mkdir "$tmp/direct-objects"
        "${profile[@]}"
        "${profile[@]}" --objects "$tmp/direct-objects"
        cp "$tmp"/direct-objects/velc_alloc* "$stage"
        for one in "$tmp"/direct-objects/*.o; do cmp "$one" "$stage/${one##*/}"; done
    fi
    list=$(python3 verification/components.py members)
    read -r -a members <<< "$list"
    # libc.so is made of the whole units. A program gets a member for each function.
    (cd "$stage"; ar crsD libvelc-units.a "${members[@]}")
    python3 tools/split_unit.py "$stage/libvelc.a" "${members[@]/#/$stage/}"
    python3 tools/archive_check.py "$stage" "$stage/libvelc.a" "${members[@]%.o}"
    python3 tools/early.py "$stage"
    # Calls between members reach the definition that was checked against their entry.
    python3 verification/contracts.py --archive "$stage/libvelc.a"
    # The crates that the units will be: docs/structure.md. The profiles have the same names.
    [[ $mode != "${modes[0]}" ]] || python3 tools/structure/map.py check "$stage"
    # What is behind each name is what the table of proofs says.
    if [[ $mode == default ]]; then python3 verification/entries.py x86_64 --check "$stage/libvelc-units.a" "$stage/ldso.o"; fi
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
       --whole-archive "$stage/libvelc-units.a" --no-whole-archive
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
        -o "$stage/libvelc.so" "$stage/velc.o" "$stage/hosted-fnmatch.o" \
        -u __flt_rounds -u feclearexcept -u fegetenv -u fegetexceptflag -u fegetround -u feholdexcept \
        -u feraiseexcept -u fesetenv -u fesetexceptflag -u fesetround -u fetestexcept -u feupdateenv \
        "$stage/libvelc.a"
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
