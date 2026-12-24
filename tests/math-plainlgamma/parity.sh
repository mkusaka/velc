#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$root"; source tools/env.sh
c=$(realpath "${1:-target/velc}")
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cc="$MUSL_PREFIX/bin/musl-gcc"
t=tests/math-plainlgamma
ar p "$c/libvelc.a" lgammar.o > "$d/owner.o"
python3 "$t/abi.py" "$d/owner.o" "$c/libc.so" "$MUSL_SO"
"$cc" -O2 -fno-builtin -fPIC -c "$t/state.c" -o "$d/state.o"
"$cc" -static -no-pie "$d/state.o" -o "$d/ref"
ld -static -z noexecstack "$c/crt1.o" "$d/state.o" "$c/libvelc.a" -o "$d/native"
"$d/ref" > "$d/reference"
"$d/native" | cmp - "$d/reference"
cat > "$d/expected" <<'ROWS'
initial 0 0 1
write-weak 77 77
write-strong 29 29
plain64 0x1.43f89a3f0edd6p+0 -1 -1
plain32 0x1.b85816p-1 1 1
reentrant64 0x1.43f89a3f0edd6p+0 -1 1 1
reentrant32 -0x1.ccbf9p-5 -1 1 1
ROWS
cmp "$d/reference" "$d/expected"

# Use the actual SDK compiler. Only the interpreter symlink is swapped.
mkdir "$d/sdk"
ln -s "$c/Scrt1.o" "$d/sdk/Scrt1.o"
ln -s "$c/libc.so" "$d/sdk/libc.so"
VELC_OUT="$d/sdk" "$root/tools/velc-cc" --velc-dynamic -O2 "$t/state.c" -o "$d/sdk-pie"
readelf -rW "$d/sdk-pie" > "$d/relocs"
grep -Eq 'R_X86_64_GLOB_DAT +[[:xdigit:]]+ __signgam ' "$d/relocs"
grep -Eq 'R_X86_64_GLOB_DAT +[[:xdigit:]]+ signgam ' "$d/relocs"
! grep -q R_X86_64_COPY "$d/relocs"
"$d/sdk-pie" | cmp - "$d/reference"
ln -sfn "$MUSL_SO" "$d/sdk/libc.so"
"$d/sdk-pie" | cmp - "$d/reference"

# Normal non-PIC PIE compilation, no SDK/nocopyreloc workaround.
# Test both ordinary link providers while running each PIE unchanged behind both interpreters.
"$cc" -O2 -fno-builtin -fPIE -c "$t/state.c" -o "$d/pie.o"
P=(-pie -Wl,--dynamic-linker,"$d/provider",-z,now,-z,relro,--hash-style=both)
"$cc" "${P[@]}" "$d/pie.o" -o "$d/copy-musl"
cc -nostdlib "${P[@]}" "$c/Scrt1.o" "$d/pie.o" -L"$c" -l:libc.so -o "$d/copy-native"
check_copy() {
    readelf -rW "$1" > "$d/relocs"
    grep -Eq 'R_X86_64_COPY +[[:xdigit:]]+ (__signgam|signgam) ' "$d/relocs"
    ln -sfn "$MUSL_SO" "$d/provider"
    "$1" | cmp - "$2"
    ln -sfn "$c/libc.so" "$d/provider"
    "$1" | cmp - "$2"
}
check_copy "$d/copy-musl" "$d/reference"
check_copy "$d/copy-native" "$d/reference"
cat > "$d/only-expected" <<'ROWS'
initial 0
reentrant 0x1.43f89a3f0edd6p+0 -1 53
plain 0x1.43f89a3f0edd6p+0 -1
ROWS
for n in __signgam signgam; do
  "$cc" -DLGAMMA_STORAGE="$n" -O2 -fPIE -fno-builtin "${P[@]}" "$t/only.c" -o "$d/copy-only"
  check_copy "$d/copy-only" "$d/only-expected"
done
echo 'PASS plain lgamma storage: co-addressed zeroed aliases, static, SDK GLOB_DAT and ordinary COPY, plain writes and reentrant isolation'
