#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(cd -- "$here/../.." && pwd)
core=$(realpath "${1:?candidate artifacts}")
musl=$(realpath "${2:?pinned musl prefix}")
out=$(mktemp -d); trap 'rm -rf -- "$out"' EXIT
sdk=("$root/tools/velc-cc")
export VELC_OUT="$core"
cd "$out"
mkdir poison
printf '#error ambient header leak\n' > poison/stdatomic.h
printf '#error ambient header leak\n' > poison/pthread.h
for std in c11 c17; do
    for profile in exec pie owned; do
        cfg=()
        case "$profile" in
          pie) cfg=(-static-pie) ;;
          owned) cfg=(--velc-dynamic) ;;
        esac
        # One SDK C object per profile and language mode, linked unmodified to
        # the candidate or, for exec, the pinned host-independent musl CRT.
        CPATH="$out/poison" C_INCLUDE_PATH="$out/poison" \
           "${sdk[@]}" "${cfg[@]}" -std="$std" -O2 -Werror -Wall -Wextra -pedantic-errors \
           -MD -MF "${std}_$profile.d" -c "$here/atomics.c" -o "${std}_$profile.o"
        test -z "$(nm -u "${std}_$profile.o" | grep -E '__atomic_|__sync_' || true)"
        "${sdk[@]}" "${cfg[@]}" -Wl,-Map="${std}_$profile.map" "${std}_$profile.o" -o "${std}_$profile"
        ! grep -E '(libatomic|libgcc_s|gcc/.*crt)' "${std}_$profile.map"
        timeout 15 env -i LC_ALL=C "./${std}_$profile" >"${std}_$profile.out"
        if [[ $profile == exec ]]; then
            "$musl/bin/musl-gcc" -static -no-pie "${std}_$profile.o" -o "$std-musl"
            timeout 15 env -i LC_ALL=C "./$std-musl" >"$std-musl.out"
        fi
        cmp "$std-musl.out" "${std}_$profile.out"
    done
done
actual=$(realpath -- "$("${VELC_CC:-cc}" -print-file-name=include)/stdatomic.h")
python3 - "$here/atomics.c" "$root/abi/musl/include" "$actual" <<'PY'
from pathlib import Path
import shlex,sys
src, sdk, compiler=map(Path,sys.argv[1:])
for dep in Path('.').glob('c*.d'):
    files={Path(p) for p in shlex.split(dep.read_text().replace('\\\n',' ').split(':',1)[1])}
    assert src in files and compiler in files and sdk/'stdatomic.h' in files, dep
    assert all(p==src or p==compiler or p.is_relative_to(sdk) for p in files), (dep,files)
PY
printf 'native C atomics 60000 60000 4 4\n' | cmp - c17_exec.out
cxx="${CXX:-c++}"
if command -v "$cxx" >/dev/null; then
    printf '#include <stdatomic.h>\n#ifdef ATOMIC_INT_LOCK_FREE\n#error C atomic namespace leaked\n#endif\nint atomic_int;\n' >visibility.cc
    VELC_CC="$cxx" "${sdk[@]}" -std=c++17 -pedantic-errors -fsyntax-only visibility.cc
    # GCC/Clang use a transitional __cplusplus value above C++20 for -std=c++2b.
    if "$cxx" -std=c++2b -x c++ -fsyntax-only /dev/null; then
        if VELC_CC="$cxx" "${sdk[@]}" -std=c++2b -fsyntax-only visibility.cc >cxx.log 2>&1; then
            echo 'C++23 stdatomic unexpectedly accepted without a C++ standard library' >&2; exit 1
        fi
        grep -F 'requires a separate C++ standard library' cxx.log >/dev/null
    fi
fi
# Use the baseline ISA, not compiler opt-ins that can inline CMPXCHG16B.
"${sdk[@]}" -std=c11 -march=x86-64 -O2 -Wno-atomic-alignment \
    -c "$here/atomic-wide-negative.c" -o wide.o
nm -u wide.o | grep -E '__atomic_' >/dev/null
if "${sdk[@]}" wide.o -o wide >wide.log 2>&1; then
    echo 'unsupported out-of-line atomics unexpectedly linked' >&2; exit 1
fi
grep -F '__atomic_' wide.log >/dev/null
if "${sdk[@]}" wide.o -latomic -o ambient >ambient.log 2>&1; then exit 1; fi
grep -F "unsupported for the native profiles: -latomic" ambient.log >/dev/null
echo 'PASS C11/C17 compiler atomics: bounded header, 60,000 multithread operations, no runtime fallback; baseline 16-byte links rejected'
