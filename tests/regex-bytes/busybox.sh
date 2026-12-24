#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname "$0")" && pwd)
source "$here/../../tools/env.sh"
built=$(realpath "${1:?pass built original BusyBox 1.37.0 115-applet musl SDK C object tree}")
core=$(realpath "${2:-$ROOT/target/velc}")
tmp=$(mktemp -d); trap 'rm -rf -- "$tmp"' EXIT
cd "$built"
mapfile -d '' objects < <(find . -type f \( -name lib.a -o -name built-in.o \) ! -path ./applets/built-in.o -print0 | sort -z)
test "${#objects[@]}" -gt 0
grep -Ex '#define[[:space:]]+NUM_APPLETS[[:space:]]+115' include/applet_tables.h >/dev/null
sha256sum applets/built-in.o "${objects[@]}" .config editors/awk.c include/applet_tables.h >"$tmp/inputs"
printf 'Original object/compiler config manifest: ' >&2; sha256sum <"$tmp/inputs" >&2
link(){
    local name=$1 crt=$2 lib=$3
    ld -static --gc-sections -z noexecstack -Map "$tmp/$name.map" -o "$tmp/busybox-$name" "$crt" \
        applets/built-in.o --start-group "${objects[@]}" "$lib" --end-group
    sed -n 's/^LOAD //p' "$tmp/$name.map" | cmp - <(printf '%s\n' "$crt" applets/built-in.o "${objects[@]}" "$lib")
    test -z "$(nm -u "$tmp/busybox-$name")"
    if readelf -lW "$tmp/busybox-$name" | grep -Eq 'INTERP|DYNAMIC'; then exit 1; fi
    nm "$tmp/busybox-$name" | awk '$NF=="awk_main"{n++}END{exit n!=1}'
    sha256sum "$lib" "$tmp/busybox-$name" >&2
}
link musl "$MUSL_PREFIX/lib/crt1.o" "$MUSL_PREFIX/lib/libc.a"
link velc "$core/crt1.o" "$core/libvelc.a"
sha256sum -c --quiet "$tmp/inputs"
python3 "$here/awk.py" "$tmp/busybox-musl" "$tmp/busybox-velc"
