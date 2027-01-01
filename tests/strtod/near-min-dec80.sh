#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
core=$(realpath "${1:-target/velc}"); M="$MUSL_PREFIX/lib"; before=${2:-}
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cc -nostdinc -isystem abi/musl/include -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -c tests/strtod/near-min-dec80.c -o "$d/matrix.o"
ld -static -z noexecstack -o "$d/musl" "$M/crt1.o" "$d/matrix.o" "$M/libc.a"
ld -static -z noexecstack -o "$d/velc" "$core/crt1.o" "$d/matrix.o" "$core/libvelc.a"
ld -pie -z noexecstack --dynamic-linker "$core/libc.so" -o "$d/pair" "$core/Scrt1.o" "$d/matrix.o" -L"$core" -lc
[[ $(readelf -dW "$d/pair" | awk '$2=="(NEEDED)"{print $NF}') == '[libc.so]' ]]
if [[ -n "$before" ]]; then
    ld -static -z noexecstack -o "$d/before" "$before/crt1.o" "$d/matrix.o" "$before/libvelc.a"
fi
for seed in 3253390657 1266833141; do
    env -i LC_ALL=C "$d/musl" "$seed" | gzip -n -1 >"$d/ref.gz"
    env -i LC_ALL=C "$d/velc" "$seed" | gzip -n -1 >"$d/native.gz"
    env -i LC_ALL=C "$d/pair" "$seed" | gzip -n -1 >"$d/owned.gz"
    env -i LC_ALL=C "$M/libc.so" "$d/pair" "$seed" | gzip -n -1 >"$d/pinned.gz"
    args=("$d/ref.gz" "$d/native.gz" "$d/owned.gz" "$d/pinned.gz")
    if [[ -n "$before" ]]; then
        env -i LC_ALL=C "$d/before" "$seed" | gzip -n -1 >"$d/prior.gz"
        args+=("$d/prior.gz")
    fi
    python3 tests/strtod/near-min-dec80.py "${args[@]}"
done
if python3 tests/strtod/near-min-dec80.py "$d/ref.gz"{,,,,} >"$d/self.log" 2>&1; then
    echo 'identical near-minimum prior stream accepted' >&2; exit 1
fi
grep -Fxq 'AssertionError: prior stream matches current policy' "$d/self.log" || { cat "$d/self.log" >&2; exit 1; }
echo 'PASS near-minimum prior: five identical streams rejected'
cc -nostdinc -isystem abi/musl/include -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -c tests/strtod/near-min-dec80-stack.c -o "$d/stack.o"
ld -static -z noexecstack -o "$d/musl-stack" "$M/crt1.o" "$d/stack.o" "$M/libc.a"
ld -static -z noexecstack -o "$d/velc-stack" "$core/crt1.o" "$d/stack.o" "$core/libvelc.a"
ld -pie -z noexecstack --dynamic-linker "$core/libc.so" -o "$d/pair-stack" "$core/Scrt1.o" "$d/stack.o" -L"$core" -lc
env -i LC_ALL=C "$d/musl-stack" >"$d/stack-reference"
env -i LC_ALL=C "$d/velc-stack" >"$d/stack-native"
env -i LC_ALL=C "$d/pair-stack" >"$d/stack-owned"
env -i LC_ALL=C "$M/libc.so" "$d/pair-stack" >"$d/stack-pinned"
cmp "$d/stack-reference" "$d/stack-native"
cmp "$d/stack-reference" "$d/stack-owned"
cmp "$d/stack-reference" "$d/stack-pinned"
[[ $(wc -l <"$d/stack-native") == 8 ]]
echo 'Eight near-minimum conversions under separate read-only input guards and a protected 16 KiB stack'
