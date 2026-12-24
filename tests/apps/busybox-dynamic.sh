#!/usr/bin/env bash
# Build the reference applet once. Link a single PIE directly against pinned musl; switch only an isolated
# PT_INTERP target between that loader and velc (no system installer).
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
mode=${1:-echo}
case "$mode" in
    wide) mapfile -t applets < <(python3 -c 'import json; j=json.load(open("tests/apps/busybox-wide-profile.json"));print(*j["base"],*j["extension"],sep="\n")');;
    field|field-gnu) applets=(ascii base32 base64 basename bunzip2 bzcat bzip2 cat chmod cksum clear cmp comm cp cut dd dirname dos2unix du echo expand factor false fold gunzip gzip head hexdump link ln lzma md5sum mkdir mkfifo mv nl od paste printenv pwd readlink realpath rev rm rmdir sha1sum sha256sum sha512sum sleep sort split strings sum tac tail tee touch tr true truncate tsort uname unexpand uniq unix2dos unlink unlzma unxz usleep wc which xxd xz zcat) ;;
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
core=$(realpath "${2:-$ROOT/target/velc}")
out="$ROOT/target/tests/busybox-dynamic-$mode"
mkdir -p "$out"
tree=$(mktemp -d "$out/src-XXXXXXXX")
trap 'rm -rf -- "$tree"' EXIT
git -C "$reference" archive "$revision" | tar -xf - -C "$tree"
cd "$tree"
# Rebuild the extended corpus with ordinary -fPIE data copies and no
# SysV hash. Keep the old eager, PIC profile as a distinct regression test.
code_model=-fPIC
if [[ $mode == field-gnu ]]; then code_model=-fPIE; fi
opts=(CC="$MUSL_PREFIX/bin/musl-gcc" HOSTCC=cc "EXTRA_CFLAGS=$code_model -ftls-model=initial-exec")
make -s -j4 "${opts[@]}" allnoconfig >"$out/config.log" 2>&1
python3 - "$mode" "$ROOT/tests/apps/busybox-wide-profile.json" "${applets[@]}" <<'PY'
from pathlib import Path
import sys
cfg=Path(".config")
text=cfg.read_text()
for key, state in [("SH_IS_ASH",False),("SHELL_ASH",False),("SH_IS_NONE",True),
                   ("STATIC",False),*((a.upper(),True) for a in (sys.argv[3:]+(__import__("json").load(open(sys.argv[2]))["features"] if sys.argv[1]=="wide" else [])))]:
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
python3 - "${applets[@]}" <<'EOP'
from pathlib import Path
import re,sys
requested={{"test1":"[","test2":"[["}.get(x,x) for x in sys.argv[1:]}
actual=set(re.findall(r'^"([^"]+)" "\\0"$',Path("include/applet_tables.h").read_text(),re.M))
assert len(actual)==len(requested) and actual==requested,(actual^requested)
EOP
cp .config "$out/upstream.config"
mapfile -d '' objects < <(find . -type f \( -name lib.a -o -name built-in.o \) \
    ! -path ./applets/built-in.o -print0 | sort -z)
test ${#objects[@]} -gt 0
sha256sum applets/built-in.o "${objects[@]}" >"$out/inputs.sha256"
ldopts=(-pie --gc-sections -z nocopyreloc -z now -z relro -z text -z noexecstack --hash-style=both --dynamic-linker "$out/chosen")
if [[ $mode == field-gnu ]]; then
    ldopts=(-pie --gc-sections -z lazy -z relro -z text -z noexecstack --hash-style=gnu --dynamic-linker "$out/chosen")
fi
inputs=("$MUSL_PREFIX/lib/Scrt1.o" applets/built-in.o --start-group "${objects[@]}" --end-group)
ld "${ldopts[@]}" -Map "$out/link.map" -o "$out/elf" "${inputs[@]}" \
    -L"$MUSL_PREFIX/lib" -l:libc.so >"$out/link.log" 2>&1
if ld "${ldopts[@]}" -o "$out/missing" "${inputs[@]}" >"$out/missing.log" 2>&1; then exit 1; fi
grep -q 'undefined reference.*__libc_start_main' "$out/missing.log"
readelf -hlWdWrW "$out/elf" >"$out/elf.txt"
test "$(grep -c '(NEEDED)' "$out/elf.txt")" -eq 1
grep -Eq '(NEEDED).*\[libc.so\]' "$out/elf.txt"
if [[ $mode == field-gnu ]]; then
    grep -Fq '(GNU_HASH)' "$out/elf.txt"
    if grep -E 'BIND_NOW|\(HASH\)' "$out/elf.txt"; then exit 1; fi
    for global in stdout stdin stderr __environ optarg optind; do
        grep -Eq "R_X86_64_COPY +[[:xdigit:]]+ +$global " "$out/elf.txt"
    done
else
    grep -Fq 'BIND_NOW' "$out/elf.txt"
    if grep -q 'R_X86_64_COPY' "$out/elf.txt"; then exit 1; fi
fi
nm -D --undefined-only "$out/elf" >"$out/imports.txt"
nm -D --defined-only "$core/libc.so" >"$out/exports.txt"
awk '$1=="U"{print $2}' "$out/imports.txt" | sort -u >"$out/strong"
awk '{print $3}' "$out/exports.txt" | sort -u >"$out/owned"
comm -23 "$out/strong" "$out/owned" >"$out/gaps.txt"
test ! -s "$out/gaps.txt"
sha256sum "$out/elf" "$core/libc.so" "$MUSL_SO" >"$out/profile.sha256"
ln -sfn elf "$out/velc"
if [[ $mode == wide ]]; then
    python3 "$ROOT/tests/apps/busybox_dynamic_ownership.py" "$out" "$core/libc.so" "$MUSL_SO"
    python3 "$ROOT/tests/apps/busybox_wide_pie.py" "$out" "$core" "$MUSL_SO"
else
VELC_BB_MODEL="$code_model" VELC_BB_PRIVATE_INTERP="$out/chosen" VELC_BB_MUSL_SO="$MUSL_SO" \
    python3 "$ROOT/tests/apps/busybox_cases.py" "$out" "$core" "$revision" "${applets[@]}"
python3 "$ROOT/tests/apps/busybox_dynamic_ownership.py" "$out" "$core/libc.so" "$MUSL_SO"
fi
sha256sum -c --quiet "$out/profile.sha256"
sha256sum -c --quiet "$out/inputs.sha256"
