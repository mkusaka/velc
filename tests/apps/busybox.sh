#!/usr/bin/env bash
# Build the reference applet once. Link its *identical* objects directly via GNU
# ld against each static runtime. Neither a C compiler's default startup files
# nor the musl/gcc library search directories participate in the candidate link.
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
mode=${1:-echo}
case "$mode" in
    field) applets=(ascii base32 base64 basename bunzip2 bzcat bzip2 cat chmod cksum clear cmp comm cp cut dd dirname dos2unix du echo expand factor false fold gunzip gzip head hexdump link ln lzma md5sum mkdir mkfifo mv nl od paste printenv pwd readlink realpath rev rm rmdir sha1sum sha256sum sha512sum sleep sort split strings sum tac tail tee touch tr true truncate tsort uname unexpand uniq unix2dos unlink unlzma unxz usleep wc which xxd xz zcat) ;;
    utilities) applets=(basename cat cut dirname echo false fold head pwd readlink realpath sleep sort tail tee tr true uniq wc) ;;
    echo) applets=(echo) ;;
    cat) applets=(cat) ;;
    basic) applets=(cat echo false true) ;;
    *) echo "expected echo, cat, basic, utilities or field" >&2; exit 2 ;;
esac
revision=be7d1b7b1701d225379bc1665487ed0871b592a5
reference="$VELC_REFS/busybox-1.37.0"
test "$(git -C "$reference" rev-parse 'refs/tags/1_37_0^{commit}')" = "$revision"
test "$(git -C "$reference" rev-parse HEAD)" = "$revision"
core="$ROOT/target/velc"
out="$ROOT/target/tests/busybox-$mode"
mkdir -p "$out"
tree=$(mktemp -d "$out/src-XXXXXXXX")
trap 'rm -rf -- "$tree"' EXIT
git -C "$reference" archive "$revision" | tar -xf - -C "$tree"
cd "$tree"
opts=(CC="$MUSL_PREFIX/bin/musl-gcc" HOSTCC=cc)
make -s -j4 "${opts[@]}" allnoconfig >"$out/config.log" 2>&1
python3 - "${applets[@]}" <<'PY'
from pathlib import Path
import sys
cfg=Path(".config")
text=cfg.read_text()
for key, state in [("SH_IS_ASH",False),("SHELL_ASH",False),("SH_IS_NONE",True),
                   ("STATIC",True),*((a.upper(),True) for a in sys.argv[1:])]:
    enabled="CONFIG_"+key+"=y"
    disabled="# CONFIG_"+key+" is not set"
    if text.count(enabled)+text.count(disabled)!=1:
        raise SystemExit("unexpected configuration for "+key)
    old,new=(disabled,enabled) if state else (enabled,disabled)
    text=text.replace(old,new)
cfg.write_text(text)
PY
make -s "${opts[@]}" oldconfig </dev/null >>"$out/config.log" 2>&1
make -s -j4 "${opts[@]}" busybox_unstripped >"$out/upstream.log" 2>&1 || {
    tail -24 "$out/upstream.log"; exit 1;
}
grep -Fxq "#define NUM_APPLETS ${#applets[@]}" include/applet_tables.h
for applet in "${applets[@]}"; do
    grep -Eq "^#define APPLET_NO_${applet} [0-9]+$" include/applet_tables.h
done
cp .config "$out/upstream.config"
mapfile -d '' objects < <(find . -type f \( -name lib.a -o -name built-in.o \) \
    ! -path ./applets/built-in.o -print0 | sort -z)
test ${#objects[@]} -gt 0
sha256sum applets/built-in.o "${objects[@]}" >"$out/inputs.sha256"
link() {
    local label=$1 crt=$2 archive=$3
    local path="$out/$label"
    if ! ld -static --gc-sections -z noexecstack -Map="$path.map" -o "$path" \
        "$crt" applets/built-in.o --start-group "${objects[@]}" "$archive" \
        --end-group >"$path.link" 2>&1; then
        grep -o 'undefined reference to .*' "$path.link" | sort -u \
            >"$path.unresolved" || true
        cat "$path.unresolved" >&2
        tail -8 "$path.link" >&2
        exit 1
    fi
    test -z "$(nm -u "$path")"
    readelf -h "$path" | grep -Eq 'Type:.*EXEC'
    if readelf -lW "$path" | grep -E 'INTERP|DYNAMIC'; then exit 1; fi
    grep -Fq "$archive(" "$path.map"
    if [[ $label == velc ]]; then
        grep -Fq "$archive(runtime.o)" "$path.map"
        if grep -Eq '(^|/)(libc[.](a|so)|libgcc[^/ ]*[.]a)([[:space:](]|$)' "$path.map"; then
            echo 'candidate loaded another libc or compiler runtime' >&2; exit 1
        fi
    fi
    : >"$path.unresolved"
}
link musl "$MUSL_PREFIX/lib/crt1.o" "$MUSL_PREFIX/lib/libc.a"
link velc "$core/crt1.o" "$core/libvelc.a"
sha256sum -c --quiet "$out/inputs.sha256"
if ld -static --gc-sections -z noexecstack -o "$out/without-libc" \
        "$core/crt1.o" applets/built-in.o --start-group "${objects[@]}" \
        --end-group >"$out/missing.link" 2>&1; then
    echo 'application unexpectedly linked without any libc' >&2; exit 1
fi
grep -q 'undefined reference.*__velc_start' "$out/missing.link"
python3 "$ROOT/tests/apps/busybox_cases.py" "$out" "$core" "$revision" "${applets[@]}"
