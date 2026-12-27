#!/usr/bin/env bash
# After a build of the shipped library: the crates in it, and what a program sees of that.
set -euo pipefail
source "$(dirname -- "${BASH_SOURCE[0]}")/env.sh"
python3 proto/build.py --out "$OUT/plain" --vstd "$TOOLS"
if [[ $MACHINE == aarch64 ]]; then
    units=$(dirname "$SDK")/objs
    names=$(cd tools/aarch64 && python3 -c 'import sdk; print(*sdk.units())')
    crt=$SDK/lib
else
    # The names in the archive are those of the objects beside it.
    units=$SDK crt=$SDK
    names=$(ar t "$SDK/libvelc.a" | sed 's/\.o$//')
fi
lib=$OUT/lib
META=velc python3 proto/build.py --out "$OUT/meta" --vstd "$TOOLS"
python3 proto/library.py "$units" "$OUT/plain/rustc" "$OUT/meta/rustc" "$lib" "$crt" $names
code=0
part() { echo "=== $1"; shift; "$@" || { code=1; echo "FAILED: $*"; }; }
native() { python3 -c 'import platform, runpy, sys; platform.machine = lambda: "aarch64"; sys.argv = sys.argv[1:]; runpy.run_path(sys.argv[0], run_name="__main__")' "$@"; }
ls -l "$lib"/*/libc.*
part symbols python3 proto/symbols.py "$MUSL_LIB/lib" "$lib/present" "$lib/proto"
part programs python3 proto/programs.py "$OUT/programs" "$MUSL_LIB" "$lib"/{present,proto,entries,renamed,meta}
part threads native tests/aarch64/threads/run.py --musl "$MUSL_LIB" --velc "$lib/proto" --out "$OUT/threads"
part speed native benches/aarch64/run.py --musl "$MUSL_LIB" --velc "$lib/proto" --before "$lib/present" --glibc --work "$OUT/bench" --rounds "${ROUNDS:-9}" \
    sync/mutex sync/contended sync/cond sync/create sync/once sync/tsd
ldd --version | head -1
exit $code
