#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(realpath "${VELC_ROOT:-$here/../..}")
if [[ -n ${VELC_ENV:-} ]];then source "$VELC_ENV";else source "$root/tools/env.sh";fi
elf=$(realpath "${VELC_ELF_DIR:-$root/target/velc}")
src=$(realpath "${VELC_WF_SOURCE:-$root/crates/velc-strtod/src}")
sdk=$(realpath "${VELC_SDK_HEADERS:-$root/abi/musl/include}")
M=${MUSL_PREFIX:?Set MUSL_PREFIX}
out=${VELC_TEST_OUT:-$(mktemp -d)}
mkdir -p "$out"; cd "$out"
cc=${CC:-cc}
v=$(dirname "$(realpath "$(command -v verus)")")
f=(--edition 2024 --crate-name velc_strtod --crate-type lib -Copt-level=3 -Cpanic=abort -Crelocation-model=pic -Ccodegen-units=1 -Cmetadata=velc --emit=obj "$src/standalone.rs")
for p in compat exact; do
    x=()
    if [[ $p == exact ]];then x=(--cfg velc_fp_exact_ieee);fi
    verus --no-cheating --output-json --compile "${f[@]}" "${x[@]}" -o "$p.o" >"$p.verus.json"
    rustc "${f[@]}" "${x[@]}" --extern "vstd=$v/libvstd.rlib" -L"dependency=$v" -o "$p-normal.o"
    cmp "$p.o" "$p-normal.o"
    clippy-driver "${f[@]}" "${x[@]}" --extern "vstd=$v/libvstd.rlib" -L"dependency=$v" -D warnings -o "$p-lint.o"
done
cp "$elf/strtod.o" member.o
cmp member.o compat.o
python3 "$root/verification/static.py" strtod compat.verus.json
python3 "$here/abi.py" "$M/lib/libc.a" compat.o exact.o "$M/lib/libc.so" "$elf/libc.so"
mkdir -p ieee
cp "$elf/libvelc-units.a" ieee/libvelc.a
cp exact.o ieee/strtod.o
(cd ieee; ar r libvelc.a strtod.o)
ld -shared -e _dlstart --dynamic-list="$root/crates/velc-ldso/src/dynamic.list" -soname libc.so -z defs -z now -z relro -z text -z noexecstack --hash-style=both --build-id=sha1     -o ieee/libc.so "$elf/ldso.o" --whole-archive ieee/libvelc.a --no-whole-archive
pdir="$PWD/ieee"
for t in matrix minstack; do
    "$cc" -std=c11 -I"$M/include" -O2 -Wall -Wextra -Werror -fno-builtin -fPIE -c "$here/$t.c" -o "$t.o"
    ld -static -z noexecstack -o "$t-musl" "$M/lib/crt1.o" "$t.o" "$M/lib/libc.a"
    ld -static -z noexecstack -Map="$t.map" -o "$t-compat" "$elf/crt1.o" "$t.o" "$elf/libvelc.a"
    ld -static -z noexecstack -o "$t-exact" "$elf/crt1.o" "$t.o" "$pdir/libvelc.a"
    for arm in compat exact; do
        dir="$elf"
        if [[ $arm == exact ]];then dir="$pdir";fi
        ld -pie --dynamic-linker "$dir/libc.so" -o "$t-$arm-pie" "$elf/Scrt1.o" "$t.o" -L"$dir" -lc
        test -z "$(nm -u "$t-$arm")"
        if readelf -lW "$t-$arm" |grep -E 'INTERP|DYNAMIC';then exit 1;fi
        test "$(readelf -dW "$t-$arm-pie" |grep -c NEEDED)" = 1
        readelf -dW "$t-$arm-pie" |grep -F 'Shared library: [libc.so]' >/dev/null
        readelf -lW "$t-$arm-pie" |grep -F "Requesting program interpreter: $dir/libc.so]" >/dev/null
    done
    grep -F 'libvelc.a(strtod-' "$t.map" >/dev/null
done
for t in musl compat exact compat-pie exact-pie; do env -i "./minstack-$t"; done
for t in musl compat compat-pie; do env -i "./matrix-$t" lexical >"$t.lex"; done
cmp musl.lex compat.lex
cmp musl.lex compat-pie.lex
test "$(wc -c <musl.lex)" = 49152
FP80_SEED=51405219 FP80_STRESS=1 python3 "$root/tests/strtold/corpus.py"
pids=()
names=(musl compat exact compat-pie exact-pie)
outs=(ref compat ieee compat-pie ieee-pie)
for j in "${!names[@]}"; do
    env -i "./matrix-${names[$j]}" <corpus.txt >"${outs[$j]}.bin" & pids+=("$!")
done
for p in "${pids[@]}"; do wait "$p"; done
cmp compat.bin compat-pie.bin
cmp ieee.bin ieee-pie.bin
python3 "$root/tests/strtold/compare.py" --strict
python3 "$root/tests/strtod/edges.py"
"$cc" -std=gnu11 -I"$M/include" -I "$PWD" -O2 -Wall -Wextra -Werror -ffreestanding -fno-builtin -fno-pie -DVELC_INPUT_SEED=274398325u -c "$root/tests/strtod/differential.c" -o narrowC.o
ld -static -o narrow-musl "$M/lib/crt1.o" narrowC.o "$M/lib/libc.a"
env -i ./narrow-musl >narrow-origin.bin
python3 "$here/bridge.py" extract narrow-origin.bin corpus32.txt
for k in double float; do
    pids=()
    for j in "${!names[@]}"; do
        env -i "./matrix-${names[$j]}" "$k" <corpus32.txt >"${outs[$j]}-$k.bin" & pids+=("$!")
    done
    for p in "${pids[@]}"; do wait "$p"; done
    cmp "ref-$k.bin" "compat-$k.bin"
    cmp "compat-$k.bin" "compat-pie-$k.bin"
    cmp "ieee-$k.bin" "ieee-pie-$k.bin"
    # 19797 words in 4 rounding modes and 2 encodings, 32 bytes each
    test "$(wc -c <"ref-$k.bin")" = 5068032
done
python3 "$here/bridge.py" project corpus32.txt ieee-double.bin ieee-float.bin ieee32-C.bin ieee32-UTF.bin
for a in C UTF; do python3 "$root/tests/strtod/oracle.py" "ieee32-$a.bin";done
hostinclude=$("$cc" -print-file-name=include)
"$cc" -std=c11 -fPIE -ffreestanding -fno-builtin -nostdinc -isystem "$sdk" -isystem "$hostinclude" -Wall -Wextra -Werror -c "$here/sdk.c" -o sdk.o
c++ -x c++ -std=c++17 -ffreestanding -fno-builtin -nostdinc -isystem "$sdk" -isystem "$hostinclude" -Wall -Wextra -Werror -fsyntax-only "$here/sdk.c"
ld -static -o sdk-native "$elf/crt1.o" sdk.o "$elf/libvelc.a"
ld -pie --dynamic-linker "$elf/libc.so" -o sdk-pie "$elf/Scrt1.o" sdk.o -L"$elf" -lc
env -i ./sdk-native
env -i ./sdk-pie
echo 'Native wide-argument C/C++ SDK and 16 KiB stack, exact 32/64/80 default pinned and independent mathematical policies validated on static and owned PIE'
