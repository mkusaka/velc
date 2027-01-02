#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(realpath "${VELC_ROOT:-$here/../..}")
if [[ -n ${VELC_ENV:-} ]]; then source "$VELC_ENV"; else source "$root/tools/env.sh"; fi
elf=$(realpath "${VELC_ELF_DIR:-$root/target/velc}")
musl=${MUSL_PREFIX:?Set MUSL_PREFIX}
cc="$musl/bin/musl-gcc"
v=$VERUS_DIR
out=${VELC_TEST_OUT:-$(mktemp -d)}
mkdir -p "$out"; cd "$out"
for name in scan strtod strtod-ieee; do
    module=$name; cfg=()
    if [[ $name == strtod-ieee ]]; then module=strtod;cfg+=(--cfg velc_fp_exact_ieee);fi
    source="$root/crates/velc-$module/src/standalone.rs"
    flags=(--crate-name "velc_$module" --edition 2024 --crate-type lib -Copt-level=3 -Cpanic=abort -Crelocation-model=pic -Ccodegen-units=1 -Cmetadata=velc --emit=obj "$source")
    # The bodies that scan trusts are named in static.py, which allows no other.
    strict=(--no-cheating); if [[ $name == scan ]]; then strict=(); fi
    verus "${strict[@]}" --output-json --compile "${cfg[@]}" "${flags[@]}" -o "$name.o" >"$name.json"
    velc-with rustc "${cfg[@]}" "${flags[@]}" --extern "vstd=$v/libvstd.rlib" -L"dependency=$v" -o "$name-rustc.o"
    cmp "$name.o" "$name-rustc.o"
    velc-with clippy-driver "${cfg[@]}" "${flags[@]}" --extern "vstd=$v/libvstd.rlib" -L"dependency=$v" -o "$name-clippy.o" -Dwarnings
    if [[ $name != strtod-ieee ]]; then
        cp "$elf/$name.o" "$name-archive.o"
        cmp "$name.o" "$name-archive.o"
        python3 "$root/verification/static.py" "$name" "$name.json"
    fi
done
readelf -sW strtod.o | grep -E 'FUNC +GLOBAL +HIDDEN.*__velc_scan_float80$' >/dev/null
test -z "$(nm -D "$elf/libc.so" |grep '__velc_scan_float80' || :)"
"$cc" -O2 -ffreestanding -fno-builtin -Wall -Wextra -Werror -fno-pie -c "$here/diff-scan80.c" -o diff-scan80.o
"$cc" -static diff-scan80.o -o reference
ld -static -z noexecstack -Map=scan80.map -o candidate "$elf/crt1.o" diff-scan80.o "$elf/libvelc.a"
ld -static -z noexecstack -Map=scan80-exact.map -o exact "$elf/crt1.o" diff-scan80.o strtod-ieee.o "$elf/libvelc.a"
for f in reference candidate exact; do
    test -z "$(nm -u "$f")"
    test -z "$(readelf -lW "$f"|grep -E 'INTERP|DYNAMIC' || :)"
    "./$f" stack
done
./reference >ref.bin
./candidate >cand.bin
python3 "$here/compare.py"
"$cc" -O2 -ffreestanding -fno-builtin -Wall -Wextra -Werror -fno-pie -c "$here/short-window.c" -o short-window.o
"$cc" -static short-window.o -o short-window-musl
ld -static -z noexecstack -o short-window-velc "$elf/crt1.o" short-window.o "$elf/libvelc.a"
./short-window-musl >short-window-ref.txt
./short-window-velc >short-window-cand.txt
diff -u short-window-ref.txt short-window-cand.txt
[[ $(wc -l <short-window-cand.txt) == 1224 ]]
echo 'PASS 1224 window, radix, tail, exponent, special and prepacked-clip records at PC24/53/64'
for mode in 0 1; do
    "$cc" -O2 -ffreestanding -fno-builtin -Wall -Wextra -Werror -fno-pie -DEXACT_POLICY="$mode" -c "$here/policy.c" -o policy.o
    override=()
    if [[ $mode == 1 ]];then override=(strtod-ieee.o);fi
    ld -static -z noexecstack -Map="policy$mode.map" -o "policy$mode" "$elf/crt1.o" policy.o "${override[@]}" "$elf/libvelc.a"
    "./policy$mode"
done

# The same position/bytes/error matrix through each native owned interpreter.
rm -f provider
"$cc" -O2 -fPIC -ffreestanding -fno-builtin -Wall -Wextra -Werror -c "$here/diff-scan80.c" -o diff-pic.o
"$cc" -pie "-Wl,--dynamic-linker,$PWD/provider" diff-pic.o -o pair
readelf -lW pair | grep -F "Requesting program interpreter: $PWD/provider]" >/dev/null
test "$(readelf -dW pair |grep -c NEEDED)" = 1
readelf -dW pair |grep -F "Shared library: [libc.so]" >/dev/null
for arm in ref cand;do
    library="$musl/lib/libc.so"
    if [[ $arm == cand ]];then library="$elf/libc.so";fi
    ln -sf "$library" provider
    timeout 30 env -i "$PWD/pair" stack
    timeout 30 env -i "$PWD/pair" >"$arm.bin"
done
rm provider
python3 "$here/compare.py"
echo 'native static and interpreter scan80, distinct IEEE witness and guarded 16KiB stack passed'
