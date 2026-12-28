#!/usr/bin/env bash
set -euo pipefail
ulimit -c 0
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
core=${1:-target/velc}
out="target/tests/${core##*/}-pie"
mkdir -p "$out"
opts=(-static -pie --no-dynamic-linker -z now -z relro -z noexecstack -z text)
ccflags=(-std=c11 -O2 -Wall -Wextra -Werror -ffreestanding -fno-builtin -fstack-protector-all)
"$MUSL_PREFIX/bin/musl-gcc" "${ccflags[@]}" -fPIE -c tests/pie/smoke.c -o "$out/app.o"
ld "${opts[@]}" -o "$out/musl" "$MUSL_PREFIX/lib/rcrt1.o" "$out/app.o" "$MUSL_PREFIX/lib/libc.a"
ld "${opts[@]}" -Map="$out/velc.map" -o "$out/velc" "$core/rcrt1.o" "$out/app.o" "$core/libvelc.a"
grep -Fq "$core/libvelc.a(pie-" "$out/velc.map"
grep -Fq "$core/libvelc.a(runtime-" "$out/velc.map"
# The bootstrap text and read-only local jump table have no external, GOT,
# absolute or TLS references that would themselves require relocation.
test -z "$(nm -u "$core/pie.o")"
readelf -rW "$core/pie.o" >"$out/bootstrap-relocations.txt"
awk '/R_X86/ && ($3!="R_X86_64_PC32" || $5!~/^\.(text|rodata)\.__velc_relocate(_interp)?$/){exit 1}' "$out/bootstrap-relocations.txt"
objdump -drw "$core/pie.o" >"$out/bootstrap.txt"
if grep -Eq '(%fs:|%gs:|[[:space:]]call[q]?[[:space:]])' "$out/bootstrap.txt"; then
    echo "pre-relocation call or TLS access" >&2; exit 1
fi
inspect() {
    local exe=$1
    readelf -h "$exe" | grep -Eq 'Type:.*DYN'
    if readelf -lWd "$exe" | grep -E 'INTERP|NEEDED|TEXTREL'; then exit 1; fi
    test -z "$(nm -u "$exe" 2>/dev/null | grep -v ' w nobody$')"
    local rc=0
    timeout 8 env -i PIE_PROBE=1 "$exe" normal >"$exe.stdout" 2>"$exe.stderr" || rc=$?
    test "$rc" = 39
    test ! -s "$exe.stderr"
    printf 'static PIE\ndtor\n' | cmp - "$exe.stdout"
}
test -n "$(readelf -dW "$out/velc" | grep PLTGOT)"  # what the call of nobody is there for
inspect "$out/musl"
inspect "$out/velc"
echo "PASS static PIE: native TLS, pointers, constructors/destructors, PHDR, errno, allocator, same app object"
# musl starts what a linker makes with other options too.
"$MUSL_PREFIX/bin/musl-gcc" "${ccflags[@]}" -DANY_LAYOUT -fPIE -c tests/pie/smoke.c -o "$out/any.o"
layouts=("" "-z execstack" "-z norelro" "-z now" "-z lazy" "-z separate-code" "-z noseparate-code"
    "-z pack-relative-relocs" "-z pack-relative-relocs -z norelro" "-z max-page-size=0x200000" "-Bsymbolic"
    "--hash-style=sysv" "--hash-style=both" "--gc-sections" "-s")
linkers=(ld)
# Two writable segments.
if command -v ld.lld >/dev/null; then linkers+=(ld.lld); fi
set -E
trap 'echo "static PIE from $linker ${layout:-default}: $side fails" >&2' ERR
side=link
for linker in "${linkers[@]}"; do
    for layout in "${layouts[@]}"; do
        if [[ $linker == ld.lld ]]; then layout=${layout/pack-relative-relocs/pack-relative-relocs --pack-dyn-relocs=relr}; fi
        read -ra extra <<<"$layout"
        "$linker" -static -pie --no-dynamic-linker "${extra[@]}" -o "$out/any-musl" "$MUSL_PREFIX/lib/rcrt1.o" "$out/any.o" "$MUSL_PREFIX/lib/libc.a"
        "$linker" -static -pie --no-dynamic-linker "${extra[@]}" -o "$out/any-velc" "$core/rcrt1.o" "$out/any.o" "$core/libvelc.a"
        for side in musl velc; do
            inspect "$out/any-$side"
        done
        side=link
    done
done
trap - ERR
set +E
python3 tests/pie/tags.py --musl "$MUSL_PREFIX" --velc "$core"
echo "PASS static PIE layouts: ${#layouts[@]} option sets with ${linkers[*]}"
if [[ $core == target/velc ]]; then
    python3 tests/pie/controls.py "$out/velc"
    VELC_OUT="$core" tools/velc-cc -static-pie "${ccflags[@]}" tests/pie/smoke.c -o "$out/sdk"
    inspect "$out/sdk"
    VELC_OUT="$core" tools/velc-cc -static-pie "${ccflags[@]}" -c tests/pie/smoke.c -o "$out/sdk.o"
    VELC_OUT="$core" tools/velc-cc -static-pie "$out/sdk.o" -o "$out/split"
    inspect "$out/split"
    # Missing self-relocator must be diagnosed at link time.
    if ld "${opts[@]}" -o "$out/missing" "$core/rcrt1.o" "$out/app.o" >"$out/missing.log" 2>&1; then
        echo "missing self-relocator linked" >&2; exit 1
    fi
    grep -q 'undefined reference.*__velc_relocate' "$out/missing.log"
    echo "PASS static PIE driver: one-step, split, no host runtime, missing bootstrap rejected"
fi
