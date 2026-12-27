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
python3 proto/inline.py "$OUT/inlined"
python3 proto/build.py --out "$OUT/inline" --vstd "$TOOLS" --tree "$OUT/inlined"
INLINE=$OUT/inline/rustc python3 proto/library.py "$units" "$OUT/plain/rustc" "$OUT/meta/rustc" "$lib" "$crt" $names
code=0
# ONLY=symbols runs only the parts of that name.
part() { [[ -z ${ONLY:-} || $1 == "$ONLY"* ]] || return 0; echo "=== $1"; shift; "$@" || { code=1; echo "FAILED: $*"; }; }
native() { python3 -c 'import platform, runpy, sys; platform.machine = lambda: "aarch64"; sys.argv = sys.argv[1:]; runpy.run_path(sys.argv[0], run_name="__main__")' "$@"; }
ls -l "$lib"/*/libc.*
part symbols python3 proto/symbols.py "$MUSL_LIB/lib" "$lib/present" "$lib/proto" "$lib/fine"
part programs python3 proto/programs.py "$OUT/programs" "$MUSL_LIB" "$lib"/{present,proto,entries,fine,allfine,presentfine,inline,renamed,meta}
# On x86-64 "present" fails in "stack" too: that test is for AArch64 there.
for side in present proto fine allfine; do
    part "threads $side" native tests/aarch64/threads/run.py --musl "$MUSL_LIB" --velc "$lib/$side" --out "$OUT/threads-$side" >"$OUT/threads.log" 2>&1
    [[ -n ${ONLY:-} ]] || grep -E "^(===|FAILED)|exit musl|aio_reuse|different [a-z_]*:[1-3]$" "$OUT/threads.log" || true
done
part speed native benches/aarch64/run.py --musl "$MUSL_LIB" --velc "$lib/fine" --before "$lib/present" --glibc --work "$OUT/bench" --rounds "${ROUNDS:-9}" \
    sync/mutex sync/contended sync/cond sync/create sync/once sync/tsd
# The same with the short functions in the entries, as "velc"; "before" is the prototype.
part speed-inline native benches/aarch64/run.py --musl "$MUSL_LIB" --velc "$lib/inline" --before "$lib/fine" --work "$OUT/bench2" --rounds "${ROUNDS:-9}" sync/mutex sync/once sync/tsd
(ldd --version || true) 2>&1 | sed -n 1p
exit $code
