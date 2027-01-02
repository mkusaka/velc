#!/usr/bin/env bash
# Run only after the normal build; do not assemble substitute checks here.
set -euo pipefail
arch=${1:?expected architecture}
lib=${2:?expected library output directory}
z3=${3:?expected pinned Z3 executable}
time -p python3 -B verification/asm/inventory.py "$arch" --wrong >/dev/null
time -p python3 -B verification/asm/pages.py --z3 "$z3"
time -p python3 -B verification/asm/string_pad.py --z3 "$z3"
case "$arch" in
    x86_64)
        archive=$lib/velc/libvelc.a
        dsos=("$lib/velc/libc.so" "$lib/velc/libvelc.so")
        time -p python3 -B verification/asm/ctype_aliases.py "$arch" "$archive" "${dsos[@]}"
        time -p python3 -B verification/asm/wctype_aliases.py "$archive" "${dsos[0]}"
        time -p python3 -B verification/asm/wctype_aliases.py --legacy "$archive" "${dsos[0]}"
        memset=() stdio=()
        for profile in velc sse2 avx2 direct; do
            out=$lib/$profile
            # Hosted omits the wide descriptors and database providers, but exports collation.
            time -p python3 -B verification/asm/wctype_aliases.py --collation "$out/libvelc.a" "$out/libc.so" "$out/libvelc.so"
            time -p python3 -B verification/asm/wctype_aliases.py --hosted-strings "$out/libvelc.a" "$out/libc.so" "$out/libvelc.so"
            time -p python3 -B verification/asm/startup.py "$arch" "$out" --z3 "$z3"
            time -p python3 -B verification/asm/ld_start.py "$arch" "$out/libc.so" --z3 "$z3"
            time -p python3 -B verification/asm/sigreturn.py "$arch" "$out/libvelc.a" "$out/libc.so" --z3 "$z3"
            time -p python3 -B verification/asm/cancel_gate.py "$arch" "$out/libvelc.a" "$out/libc.so" --z3 "$z3"
            time -p python3 -B verification/asm/vfork.py "$arch" "$out/libvelc.a" "$out/libc.so" --z3 "$z3"
            time -p python3 -B verification/asm/unmap_exit.py "$arch" "$out/libvelc.a" "$out/libc.so" --z3 "$z3"
            time -p python3 -B verification/asm/thread_launch.py "$arch" "$out/libvelc.a" "$out/libc.so" --z3 "$z3"
            time -p python3 -B verification/asm/clone_raw.py "$arch" "$out/libvelc.a" "$out/libc.so" --z3 "$z3"
            time -p python3 -B verification/asm/jump_frame.py "$arch" "$out/libvelc.a" "$out/libc.so" --z3 "$z3"
            time -p python3 -B verification/asm/sigjump.py "$arch" "$out/libvelc.a" "$out/libc.so" --z3 "$z3"
            time -p python3 -B verification/asm/exec_variadic.py "$arch" "$out/libvelc.a" "$out/libc.so" --z3 "$z3"
            time -p python3 -B verification/asm/cxa_finalize.py "$arch" "$out/libvelc.a" "$out/libc.so" --hosted "$out/libvelc.so"
            time -p python3 -B verification/asm/tlsdesc.py "$arch" "$out/libc.so" --z3 "$z3"
            time -p python3 -B verification/asm/strlen_x86.py "$out/libvelc.a" "$out/libc.so" "$out/libvelc.so" --z3 "$z3"
            time -p python3 -B verification/asm/copy_forward.py "$arch" "$out/libvelc.a" "$out/libc.so" "$out/libvelc.so"
            time -p python3 -B verification/asm/wide_transfer.py "$arch" "$out/libvelc.a" "$out/libc.so" --hosted "$out/libvelc.so" --z3 "$z3"
            memset+=("$out/libvelc.a" "$out/libc.so" "$out/libvelc.so")
            stdio+=("$out/libvelc.a" "$out/libc.so")
            time -p python3 -B verification/asm/zero_forward.py "$arch" "$out/libvelc.a" "$out/libc.so" "$out/libvelc.so"
        done
        time -p python3 -B verification/asm/stdio_variadic.py "$arch" "${stdio[@]}" --z3 "$z3"
        time -p python3 -B verification/asm/timer_context.py "$arch" "${stdio[@]}" --z3 "$z3"
        time -p python3 -B verification/asm/tls_identity.py "$arch" "${stdio[@]}" --z3 "$z3"
        time -p python3 -B verification/asm/process_exit.py "$arch" "${stdio[@]}" --z3 "$z3"
        time -p python3 -B verification/asm/exit_thunk.py "$arch" "${stdio[@]}"
        time -p python3 -B verification/asm/fenv.py "$arch" "${stdio[@]}" --z3 "$z3"
        time -p python3 -B verification/asm/plain_io.py "$arch" "${stdio[@]}" --z3 "$z3"
        time -p python3 -B verification/asm/memset_x86.py "${memset[@]}" --z3 "$z3"
        time -p python3 -B verification/asm/memcmp_x86.py "$lib" --z3 "$z3"
        for profile in velc sse2 avx2 direct; do
            out=$lib/$profile
            time -p python3 -B verification/asm/bcmp_forward.py "$arch" "$out/libvelc.a" "$out/libc.so" "$out/libvelc.so"
        done
        time -p python3 -B verification/asm/memcpy_x86.py "$lib" --z3 "$z3" ;;
    aarch64)
        time -p python3 -B verification/mask-refinement.py --z3 "$z3"
        time -p python3 -B verification/asm/string_windows.py --z3 "$z3"
        time -p python3 -B verification/asm/ctype_aliases.py "$arch" "$lib/libc.a" "$lib/libc.so"
        time -p python3 -B verification/asm/wctype_aliases.py "$lib/libc.a" "$lib/libc.so"
        time -p python3 -B verification/asm/wctype_aliases.py --legacy "$lib/libc.a" "$lib/libc.so"
        time -p python3 -B verification/asm/startup.py "$arch" "$lib" --z3 "$z3"
        time -p python3 -B verification/asm/ld_start.py "$arch" "$lib/libc.so" --z3 "$z3"
        time -p python3 -B verification/asm/sigreturn.py "$arch" "$lib/libc.a" "$lib/libc.so" --z3 "$z3"
        time -p python3 -B verification/asm/cancel_gate.py "$arch" "$lib/libc.a" "$lib/libc.so" --z3 "$z3"
        time -p python3 -B verification/asm/vfork.py "$arch" "$lib/libc.a" "$lib/libc.so" --z3 "$z3"
        time -p python3 -B verification/asm/unmap_exit.py "$arch" "$lib/libc.a" "$lib/libc.so" --z3 "$z3"
        time -p python3 -B verification/asm/thread_launch.py "$arch" "$lib/libc.a" "$lib/libc.so" --z3 "$z3"
        time -p python3 -B verification/asm/clone_raw.py "$arch" "$lib/libc.a" "$lib/libc.so" --z3 "$z3"
        time -p python3 -B verification/asm/jump_frame.py "$arch" "$lib/libc.a" "$lib/libc.so" --z3 "$z3"
        time -p python3 -B verification/asm/sigjump.py "$arch" "$lib/libc.a" "$lib/libc.so" --z3 "$z3"
        time -p python3 -B verification/asm/exec_variadic.py "$arch" "$lib/libc.a" "$lib/libc.so" --z3 "$z3"
        time -p python3 -B verification/asm/stdio_variadic.py "$arch" "$lib/libc.a" "$lib/libc.so" --z3 "$z3"
        time -p python3 -B verification/asm/timer_context.py "$arch" "$lib/libc.a" "$lib/libc.so" --z3 "$z3"
        time -p python3 -B verification/asm/tls_identity.py "$arch" "$lib/libc.a" "$lib/libc.so" --z3 "$z3"
        time -p python3 -B verification/asm/process_exit.py "$arch" "$lib/libc.a" "$lib/libc.so" --z3 "$z3"
        time -p python3 -B verification/asm/exit_thunk.py "$arch" "$lib/libc.a" "$lib/libc.so"
        time -p python3 -B verification/asm/cxa_finalize.py "$arch" "$lib/libc.a" "$lib/libc.so"
        time -p python3 -B verification/asm/fenv.py "$arch" "$lib/libc.a" "$lib/libc.so" --z3 "$z3"
        time -p python3 -B verification/asm/plain_io.py "$arch" "$lib/libc.a" "$lib/libc.so" --z3 "$z3"
        time -p python3 -B verification/asm/quad_forward.py "$lib/libc.a" "$lib/libc.so"
        time -p python3 -B verification/asm/quad_leaf_termination.py "$lib/libc.a" "$lib/libc.so"
        time -p python3 -B verification/asm/tlsdesc.py "$arch" "$lib/libc.so" --z3 "$z3"
        time -p python3 -B verification/asm/strlen_arm.py "$lib/libc.a" "$lib/libc.so" --z3 "$z3"
        time -p python3 -B verification/asm/memset_arm.py "$lib/libc.a" "$lib/libc.so" --z3 "$z3"
        time -p python3 -B verification/asm/zero_forward.py "$arch" "$lib/libc.a" "$lib/libc.so"
        time -p python3 -B verification/asm/memcpy_arm.py "$lib/libc.a" "$lib/libc.so" --z3 "$z3"
        time -p python3 -B verification/asm/memmove_arm.py "$lib/libc.a" "$lib/libc.so" --z3 "$z3"
        time -p python3 -B verification/asm/copy_forward.py "$arch" "$lib/libc.a" "$lib/libc.so"
        time -p python3 -B verification/asm/wide_transfer.py "$arch" "$lib/libc.a" "$lib/libc.so" --z3 "$z3"
        time -p python3 -B verification/asm/memcmp_arm.py "$lib/libc.a" "$lib/libc.so" --z3 "$z3"
        time -p python3 -B verification/asm/bcmp_forward.py "$arch" "$lib/libc.a" "$lib/libc.so" ;;
    *) exit 2 ;;
esac
