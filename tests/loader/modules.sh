#!/usr/bin/env bash
# Sourced only by check.sh; all DSOs are compiled here from local fixtures.
# A single PIE is reused across both private interpreters.
cc="$MUSL_PREFIX/bin/musl-gcc"
opts=(-std=c11 -O2 -Wall -Wextra -Werror -fstack-protector-all -fno-builtin)
for b in profiles use; do
    "$cc" "${opts[@]}" -fPIE -c "tests/loader/$b.c" -o "$work/$b.o"
    "$cc" -Wl,--export-dynamic,--dynamic-linker,"$work/chosen" -pie "$work/$b.o" -o "$work/$b"
done
"$cc" -static -no-pie "$work/profiles.o" -o "$work/profiles-reference"
ld -static -z noexecstack -o "$work/profiles-static" "$core/crt1.o" "$work/profiles.o" "$core/libvelc.a"
[[ ! $(nm -u "$work/profiles-static") ]]
if readelf -lW "$work/profiles-static" | grep -E 'DYNAMIC|INTERP'; then exit 1; fi
for p in gnu both; do
    switches=(-z lazy)
    if [[ $p == gnu ]]; then switches=(-z now -soname velc-object.so); fi
    ldflags=()
    for flag in "${switches[@]}"; do ldflags+=(-Xlinker "$flag"); done
    "$cc" "${opts[@]}" -fPIC -shared tests/loader/plugin.c "${ldflags[@]}" \
       -Wl,-z,relro,-z,text,--hash-style="$p" -o "$work/$p.so"
    ln -s "$p.so" "$work/$p-alias.so"
done
"$cc" "${opts[@]}" -fPIC -shared tests/loader/unsupported.c \
   -Wl,-z,relro,-z,now,-z,text,--hash-style=gnu -o "$work/unsupported.so"
# Independently prove that the installed SDK and its two native entry paths
# can produce the same application and component with no reference runtime.
VELC_OUT="$core" tools/velc-cc --velc-dynamic "${opts[@]}" -Wl,--export-dynamic tests/loader/use.c -o "$work/sdk-dl"
VELC_OUT="$core" tools/velc-cc -shared "${opts[@]}" tests/loader/plugin.c -o "$work/sdk-dl.so"
ln -s sdk-dl.so "$work/sdk-dl-alias.so"
