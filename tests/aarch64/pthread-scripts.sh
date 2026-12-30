#!/usr/bin/env bash
set -euo pipefail
[[ $(uname -m) == aarch64 ]]
d=$(mktemp -d)
export PATH="$VERUS:$PATH" VELC_REFS="$d/refs" VELC_INCLUDE="$SDK/include" RUSTUP_TOOLCHAIN=1.100.1
mkdir -p "$d"/{refs,stage,tests,abi/musl}
ln -s "$REFS/musl" "$d/refs/musl-1.2.6"
ln -s "$MUSL" "$d/refs/musl-prefix"
ln -s "$SDK/include" "$d/abi/musl/include"
ln -s "$SDK/lib/libc.a" "$d/stage/libvelc.a"
ln -s "$SDK/lib/"{crt1.o,Scrt1.o,rcrt1.o} "$d/stage/"
cp "$SDK/lib/libc.so" "$d/stage/"
cmp "$SDK/lib/libc.so" "$d/stage/libc.so"
cp -a tests/pthread-* tests/pdefault tests/pshared-barrier "$d/tests/"
cp -a tools verification crates rust-toolchain.toml "$d/"
ln -s "$PWD/docs" "$d/docs"
cd "$d"
# Use the native Linux audit architecture and syscall numbers, keeping the TID guards.
sed -i 's/0xc000003e/0xc00000b7/g;s/GUARD_TID(144)/GUARD_TID(119)/;s/GUARD_TID(142)/GUARD_TID(118)/;s/syscall(157L/syscall(167L/;s/syscall(317L/syscall(277L/' tests/pthread-sched-set/fixture.c
# Like the AArch64 units, do not call libgcc for the fixture's atomic RMWs.
sed -i 's/-std=c11 /-std=c11 -mno-outline-atomics /' tests/pthread-paired/check.sh
source tools/env.sh
"$d/tools/with-crates/verus" --output-json --compile --crate-name velc_thread_meta --crate-type lib --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -D warnings crates/velc-thread_meta/src/standalone.rs -o "$d/stage/thread_meta.o" > "$d/stage/thread_meta-verification.json"
failed=0; count=0
for script in tests/pthread-*/*.sh; do
  echo "RUN $script"
  if bash -x "$script" "$d/stage" >"$d/log" 2>&1; then echo "PASS $script"; count=$((count+1)); else tail -22 "$d/log"; echo "FAIL $script"; failed=1; fi
done
echo "$count pthread scripts passed"
[[ $failed == 0 && $count == 8 ]]
