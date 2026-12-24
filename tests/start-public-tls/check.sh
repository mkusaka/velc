#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
core=$(realpath "${1:-target/velc}");cc="$MUSL_PREFIX/bin/musl-gcc"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT;mkdir "$d/run"
path=(-Wl,-z,now,-z,relro,-rpath,'$ORIGIN')
libp="$d/libtp.so";libc="$d/libtc.so"
stage_provider() {
    "$cc" -std=c11 -O2 -fPIC -shared "${rename[@]}" tests/start-public-tls/provider.c "${path[@]}" -Wl,-soname,libtp.so -o "$libp"
}
stage_consumer() {
    "$cc" -std=c11 -O2 -fPIC -shared "${rename[@]}" "$@" tests/start-public-tls/consumer.c "${path[@]}" -Wl,-soname,libtc.so -L"$d" -Wl,--no-as-needed,-l:libtp.so -o "$libc"
}
run() { (cd "$d/run";timeout 12 env -i LC_ALL=C "$d/app" "$@"); }
for shape in normal same-elf-hash own-tls; do
    flags=(); rename=(); names=(cross_init cross_zero); own=no
    if [[ $shape == own-tls ]];then own=yes; flags=(-DOWNTLS);fi
    if [[ $shape == same-elf-hash ]];then
        names=(velc_row_Aa velc_row_BQ)
        rename=(-Dcross_init=velc_row_Aa -Dcross_zero=velc_row_BQ)
    fi
    stage_provider
    if [[ $shape == same-elf-hash ]];then
        readelf --dyn-syms -W "$libp" >"$d/provider.symbols"
        python3 - "$d/provider.symbols" "${names[@]}" <<'PYCHECK'
import sys
from pathlib import Path
def elf_hash(name):
    h = 0
    for byte in name.encode('ascii'):
        v = ((h << 4) + byte) & 0xffffffff
        h = (v ^ ((v & 0xf0000000) >> 24)) & 0x0fffffff
    return h
a,b=sys.argv[2:]
assert a != b and elf_hash(a) == elf_hash(b) == 0x70a11e1
found={}
for line in Path(sys.argv[1]).read_text().splitlines():
    fields=line.split()
    if fields and fields[-1] in (a,b):
        assert fields[-1] not in found and fields[3:6] == ['TLS','GLOBAL','DEFAULT']
        assert fields[6].isdecimal() and int(fields[6])>0 and int(fields[2])==4
        found[fields[-1]]=int(fields[1],16)
assert set(found)=={a,b} and found[a]!=found[b]
PYCHECK
    fi
    stage_consumer "${flags[@]}"
    readelf -lW "$libc" >"$d/phdr"
    if [[ $own == yes ]];then grep -q ' TLS ' "$d/phdr";else ! grep -q ' TLS ' "$d/phdr";fi
    readelf -rW "$libc" >"$d/relocs"
    for name in "${names[@]}"; do for op in DTPMOD64 DTPOFF64; do
        grep -Eq "R_X86_64_$op .* $name [+] 0$" "$d/relocs"
    done;done
    for main in no yes; do
        appflags=("${rename[@]}" "${flags[@]}"); [[ $main != yes ]] || appflags+=(-DMAIN_TLS)
        "$cc" -std=c11 -O2 -pie -fPIE "${appflags[@]}" tests/start-public-tls/app.c "${path[@]}" \
          -Wl,--dynamic-linker,"$d/owner",-rpath-link,"$d" -L"$d" -Wl,--no-as-needed,-l:libtc.so -o "$d/app"
        before=$(sha256sum "$d/app" "$libp" "$libc")
        ln -sfn "$(realpath "$MUSL_SO")" "$d/owner";run >"$d/ref" 2>"$d/ref.err"
        ln -sfn "$core/libc.so" "$d/owner";run >"$d/got" 2>"$d/got.err"
        test ! -s "$d/ref.err";test ! -s "$d/got.err";cmp "$d/ref" "$d/got"
        grep -qx 'constructors, two GD TLS imports, 5 distinct live threads' "$d/ref"
        [[ $before == "$(sha256sum "$d/app" "$libp" "$libc")" ]]
    done
done
stage_consumer -DOWNTLS -DCOLLIDE
ln -sfn "$(realpath "$MUSL_SO")" "$d/owner"
run collision-control >"$d/ref" 2>"$d/ref.err"
test ! -s "$d/ref.err"
grep -qx 'reference reached main on ambiguous TLS fixture' "$d/ref"
ln -sfn "$core/libc.so" "$d/owner";rc=0
run collision-control >"$d/got" 2>"$d/got.err" || rc=$?
[[ $rc == 127 ]];test ! -s "$d/got";test ! -s "$d/got.err"
echo 'PASS public strong startup GD TLS: unique two-name provider, importers with/without PT_TLS, six paired genuine ELF profiles including distinct TLS rows with the same SysV name hash; ambiguous TLS rejected'
