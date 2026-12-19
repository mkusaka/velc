#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
core=$(realpath "${1:-target/velc}");cc="$MUSL_PREFIX/bin/musl-gcc"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT;mkdir "$d/run"
path=(-Wl,-z,now,-z,relro,-rpath,'$ORIGIN')
libp="$d/libtp.so";libc="$d/libtc.so"
"$cc" -std=c11 -O2 -fPIC -shared tests/start-public-tls/provider.c "${path[@]}" -Wl,-soname,libtp.so -o "$libp"
stage_consumer() {
    "$cc" -std=c11 -O2 -fPIC -shared "$@" tests/start-public-tls/consumer.c "${path[@]}" -Wl,-soname,libtc.so -L"$d" -Wl,--no-as-needed,-l:libtp.so -o "$libc"
}
run() { (cd "$d/run";timeout 12 env -i LC_ALL=C "$d/app" "$@"); }
for own in no yes; do
    flags=(); [[ $own != yes ]] || flags=(-DOWNTLS)
    stage_consumer "${flags[@]}"
    readelf -lW "$libc" >"$d/phdr"
    if [[ $own == yes ]];then grep -q ' TLS ' "$d/phdr";else ! grep -q ' TLS ' "$d/phdr";fi
    readelf -rW "$libc" >"$d/relocs"
    for name in cross_init cross_zero; do for op in DTPMOD64 DTPOFF64; do
        grep -Eq "R_X86_64_$op .* $name [+] 0$" "$d/relocs"
    done;done
    for main in no yes; do
        appflags=("${flags[@]}"); [[ $main != yes ]] || appflags+=(-DMAIN_TLS)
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
echo 'PASS public strong startup GD TLS: unique two-name provider, importers with/without PT_TLS, four paired genuine ELF profiles; ambiguous TLS rejected'
