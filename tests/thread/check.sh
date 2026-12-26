#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
candidate=$(realpath "${1:-$ROOT/target/velc}")
mkdir -p "$ROOT/target/tests"
out=$(mktemp -d "$ROOT/target/tests/threads.XXXXXX")
fixtures=$ROOT/tests/thread
cd "$out"
ulimit -c 0
cc=$MUSL_PREFIX/bin/musl-gcc
opts=(-std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIE -ftls-model=initial-exec -fstack-protector-all)
record() {
    local expected=$1 label=$2 executable=$3 status=0
    shift 3
    timeout 30 "./$executable" "$@" >"$label.out" 2>"$label.err" || status=$?
    if [[ $status != "$expected" ]]; then
        printf '%s wanted exit %s and got %s\n' "$label" "$expected" "$status" >&2
        cat "$label.out" "$label.err" >&2
        return 1
    fi
}
for record_set in 'smoke:50' 'c11:52' 'tsd:48:tsd-run' 'wait:43:wait-run' 'once:45' 'sem:46' 'file:0'; do
    IFS=: read -r name expected extra <<<"$record_set"
    inputs=()
    for item in "$name" $extra; do
        "$cc" "${opts[@]}" -c "$fixtures/$item.c" -o "$item.o"
        inputs+=("$item.o")
    done
    "$cc" -static -no-pie -pthread "${inputs[@]}" -o "$name.ref"
    ld -static -z noexecstack -o "$name.exec" "$candidate/crt1.o" "${inputs[@]}" "$candidate/libvelc.a"
    ld -pie --no-dynamic-linker -z now -z relro -z text -z noexecstack -o "$name.pie" "$candidate/rcrt1.o" "${inputs[@]}" "$candidate/libvelc.a"
    "$cc" -Wl,-z,relro,-z,now,--dynamic-linker,"$out/chosen" -pie -pthread "${inputs[@]}" -o "$name.dyn"
    for linked in "$name.exec" "$name.pie"; do
        ! readelf -lW "$linked" | grep -q INTERP
        ! readelf -dW "$linked" | grep -q NEEDED
        test -z "$(nm -u "$linked")"
    done
    test "$(readelf -dW "$name.dyn" | sed -n 's/.*(NEEDED).*\[\([^]]*\)\].*/\1/p')" = libc.so
    record "$expected" "$name.ref" "$name.ref" "$out/$name.ref.fixture"
    record "$expected" "$name.exec" "$name.exec" "$out/$name.exec.fixture"
    record "$expected" "$name.pie" "$name.pie" "$out/$name.pie.fixture"
    ln -sfn "$MUSL_SO" chosen
    record "$expected" "$name.dyn-ref" "$name.dyn" "$out/$name.dyn-ref.fixture"
    ln -sfn "$candidate/libc.so" chosen
    record "$expected" "$name.dyn-velc" "$name.dyn" "$out/$name.dyn-velc.fixture"
    for probe in exec pie dyn-ref dyn-velc; do
        cmp "$name.ref.out" "$name.$probe.out"
        cmp "$name.ref.err" "$name.$probe.err"
    done
    echo "PASS native thread $name all 5 link/provider modes"
done
"$cc" "${opts[@]}" -c "$fixtures/attributes.c" -o attributes.o
"$cc" -static -no-pie -pthread attributes.o -o attributes.ref
ld -static -z noexecstack -o attributes "$candidate/crt1.o" attributes.o "$candidate/libvelc.a"
record 44 attributes.ref attributes.ref
record 44 attributes attributes
"$cc" "${opts[@]}" -fPIC -shared -DTAG=12 "$fixtures/tls-plugin.c" -Wl,-z,relro,-z,now,-z,text -o tls-initial-exec.so
# Match the scratch fixture's default GD vs deliberately unsupported IE.
"$cc" -std=c11 -O2 -Wall -Wextra -Werror -fstack-protector-all -fno-builtin -fPIC -shared -DTAG=117 "$fixtures/tls-plugin.c" -Wl,-z,relro,-z,now,-z,text,--hash-style=gnu -o tls-a.so
"$cc" -std=c11 -O2 -Wall -Wextra -Werror -fstack-protector-all -fno-builtin -fPIC -shared -DTAG=331 "$fixtures/tls-plugin.c" -Wl,-z,relro,-z,now,-z,text,--hash-style=both,-Bsymbolic -o tls-b.so
"$cc" -std=c11 -O2 -Wall -Wextra -Werror -fstack-protector-all -fno-builtin -fPIE -pie -pthread "$fixtures/tls-concurrent.c" -Wl,--export-dynamic,--dynamic-linker,"$out/chosen" -o tls-concurrent
ln -sfn "$MUSL_SO" chosen
record 51 tls-ref tls-concurrent
ln -sfn "$candidate/libc.so" chosen
record 51 tls-velc tls-concurrent
record 51 tls-reject tls-concurrent reject
cmp tls-ref.out tls-velc.out
cmp tls-ref.err tls-velc.err
echo 'PASS native concurrent mapped TLS and unsupported model rollback'
