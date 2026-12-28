#!/usr/bin/env bash
set -euo pipefail
# Fatal-path controls are disposable processes, never collect a core file.
ulimit -c 0
cd -- "$(dirname -- "${BASH_SOURCE[0]}")"
: "${MUSL_CC:?Set MUSL_CC to gcc wrapper for exact musl v1.2.6 installed prefix}"
build="$(mktemp -d)"
trap 'rm -rf -- "$build"' EXIT
rustfmt --check --edition 2024 lib.rs standalone.rs startup_checks.rs exit_plan.rs ../../velc-base/src/auxv.rs ../../velc-base/src/environment.rs
VERUS_DIR="$(dirname "$(realpath "$(command -v verus)")")"
export VERUS_DIR PATH="$PWD/../../../tools/with-crates:$PATH"
deps=(--extern "vstd=$VERUS_DIR/libvstd.rlib" -L "dependency=$VERUS_DIR")
rust_inputs=(--crate-name velc_runtime --crate-type lib --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 -Cmetadata=velc --emit obj -D warnings)
velc-with clippy-driver "${rust_inputs[@]}" "${deps[@]}" -o "$build/lint.o" standalone.rs
verus --output-json --compile "${rust_inputs[@]}" -o "$build/runtime.o" standalone.rs > "$build/runtime-verification.json"
python3 verification_check.py "$build/runtime-verification.json"
velc-with rustc "${rust_inputs[@]}" "${deps[@]}" -o "$build/normal.o" standalone.rs
cmp "$build/runtime.o" "$build/normal.o"
sha256sum "$build/runtime.o" "$build/normal.o"
if [[ -n ${VELC_REPORT_DIR:-} ]]; then
    mkdir -p "$VELC_REPORT_DIR"
    cp "$build/runtime-verification.json" "$build/runtime.o" "$build/normal.o" "$VELC_REPORT_DIR/"
fi
"${CC:-cc}" -c -o "$build/crt1.o" ../../velc-boot/src/crt1.S
ar crD "$build/libvelc-runtime.a" "$build/runtime.o"
archive="$build/libvelc-runtime.a"
crt="$build/crt1.o"
if [[ -n ${VELC_OUT:-} ]]; then
    archive="$VELC_OUT/libvelc.a"
    crt="$VELC_OUT/crt1.o"
    cmp "$crt" "$build/crt1.o"
    cp "$VELC_OUT/runtime.o" "$build/extracted.o"
    test -s "$build/extracted.o"
    cmp "$build/extracted.o" "$build/runtime.o"
    nm -g --defined-only "$build/extracted.o" | sort > "$build/actual-global"
    nm -g --defined-only "$build/runtime.o" | sort > "$build/reference-global"
    diff -u "$build/reference-global" "$build/actual-global"
fi
flags=(-O2 -Wall -Wextra -Werror -fno-pie -fstack-protector-all)
"$MUSL_CC" "${flags[@]}" -c -o "$build/smoke-c.o" smoke.c
"$MUSL_CC" -static -no-pie -o "$build/smoke-c-musl" "$build/smoke-c.o"
"${CXX:-c++}" "${flags[@]}" -fno-exceptions -fno-rtti -c -o "$build/smoke-cxx.o" smoke.cc
"$MUSL_CC" -static -no-pie -o "$build/smoke-cxx-musl" "$build/smoke-cxx.o"
for lang in c cxx; do
    ld -static -z noexecstack -o "$build/smoke-$lang-velc" -Map="$build/$lang.map" "$crt" "$build/smoke-$lang.o" "$archive"
    grep -Fq "$archive(runtime" "$build/$lang.map"
    readelf -h "$build/smoke-$lang-velc" | grep -E 'Type:.*EXEC'
    if readelf -lW "$build/smoke-$lang-velc" | grep -E 'INTERP|DYNAMIC'; then exit 1; fi
    if readelf -dW "$build/smoke-$lang-velc" | grep NEEDED; then exit 1; fi
    [ -z "$(nm -u "$build/smoke-$lang-velc")" ]
    if [ "$lang" = c ]; then target=23; else target=24; fi
    for impl in velc musl; do
        result=0
        env -i VELC=1 "$build/smoke-$lang-$impl" abc "$build/$lang-$impl.tmp" >"$build/$lang-$impl.out" || result=$?
        echo "$lang/$impl exit=$result"
        cat "$build/$lang-$impl.out"
        [ "$result" = "$target" ]
    done
    cmp "$build/$lang-velc.out" "$build/$lang-musl.out"
done
echo 'static C + C++ differential and ELF binding: PASS'

for mutation in phent:4:55 phnum:5:18446744073709551615UL phdr:3:1 secure:23:1:98 secure_shadow:0:1:98 secure_clean:0:0:99 uid:12:4294967296UL:98 gid:14:4294967296UL:98 max16:5:65536; do
    IFS=: read -r name tag value expected <<<"$mutation"
    "${CC:-cc}" -O2 -Wall -Wextra -Werror -ffreestanding -fno-stack-protector -fno-pie \
        -DBAD_TAG="$tag" -DBAD_VALUE="$value" -c reject.c -o "$build/reject.o"
    ld -static -z noexecstack --wrap=__velc_start -o "$build/reject" \
        "$crt" "$build/reject.o" "$archive"
    result=0
    "$build/reject" || result=$?
    echo "reject/$name exit=$result"
    [ "$result" = "${expected:-127}" ]
done
echo 'bad auxv shape and secure-mode controls: PASS'

"$MUSL_CC" "${flags[@]}" -c -o "$build/exit-hooks.o" exit_hooks.c
"$MUSL_CC" -static -no-pie -o "$build/exit-hooks-musl" "$build/exit-hooks.o"
ld -static -z noexecstack -o "$build/exit-hooks-velc" "$crt" "$build/exit-hooks.o" "$archive"
ulimit -c 0
python3 - "$build" <<'PYTEST'
import pathlib
import signal
import subprocess
import sys

root = pathlib.Path(sys.argv[1])
for mode, expected in (("normal", 45), ("immediate", 46), ("recursive", -signal.SIGSEGV)):
    observed = []
    for impl in ("musl", "velc"):
        p = subprocess.run([root / f"exit-hooks-{impl}", mode], capture_output=True, check=False)
        print(f"exit-hooks/{impl}/{mode} status={p.returncode}")
        if p.returncode != expected:
            raise SystemExit(f"expected {expected}; stdout={p.stdout!r}, stderr={p.stderr!r}")
        observed.append((p.stdout, p.stderr))
    if observed[0] != observed[1]:
        raise SystemExit(f"mismatching callback data: {observed!r}")
    if mode == "normal":
        assert observed[0][0].startswith(b"multi-block LIFO, reentrant grow")
    else:
        assert observed[0] == (b"", b"")
print("static atexit LIFO, callback growth and termination paths: PASS")
PYTEST

for tls in 0 1; do
    "$MUSL_CC" "${flags[@]}" -DWITH_TLS="$tls" -std=c11 -fno-builtin \
        -c image.c -o "$build/image.o"
    "$MUSL_CC" -static -no-pie -o "$build/image-musl" "$build/image.o"
    ld -static -z noexecstack -o "$build/image-velc" "$crt" "$build/image.o" "$archive"
    test -z "$(nm -u "$build/image-velc")"
    for impl in musl velc; do
        status=0
        "$build/image-$impl" || status=$?
        test "$status" = 32
    done
done
echo "PASS static image: environ first match and miss, PHDR callback and TLS address with and without PT_TLS"
