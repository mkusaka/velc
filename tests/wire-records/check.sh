#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
core=$(realpath "${1:-target/velc}");M="$MUSL_PREFIX/lib";d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
flags=(-nostdinc -isystem abi/musl/include -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin)
cc "${flags[@]}" -fPIC -c tests/wire-records/matrix.c -o "$d/pic.o"
cc "${flags[@]}" -fPIE -c tests/wire-records/matrix.c -o "$d/copy.o"
ld -static -z noexecstack -o "$d/musl" "$M/crt1.o" "$d/pic.o" "$M/libc.a"
ld -static -z noexecstack -o "$d/velc" "$core/crt1.o" "$d/pic.o" "$core/libvelc.a"
env -i LC_ALL=C "$d/musl" >"$d/ref";env -i LC_ALL=C "$d/velc" >"$d/native";cmp "$d/ref" "$d/native"
for form in pic copy;do
    ld -pie -z relro -z now -z noexecstack --dynamic-linker "$core/libc.so" -o "$d/$form" "$core/Scrt1.o" "$d/$form.o" -L"$core" -lc
    [[ $(readelf -dW "$d/$form"|awk '$2=="(NEEDED)"{print $NF}') == '[libc.so]' ]]
    readelf -lW "$d/$form" |grep -F "Requesting program interpreter: $core/libc.so]" >/dev/null
    reloc=GLOB_DAT;[[ $form != copy ]] || reloc=COPY
    readelf -Wr "$d/$form"|grep -E "R_X86_64_$reloc .* _ns_flagdata [+] 0$" >/dev/null
    env -i LC_ALL=C "$d/$form" >"$d/owned";env -i LC_ALL=C "$M/libc.so" "$d/$form" >"$d/pinned-pie"
    cmp "$d/ref" "$d/owned";cmp "$d/ref" "$d/pinned-pie"
done
for provider in "$core/libc.so" "$M/libc.so" "$d/musl" "$d/velc";do
    args=(-Ws);[[ $provider != */libc.so ]] || args=(--dyn-syms -W)
    readelf "${args[@]}" "$provider" >"$d/names"
    for fn in ns_initparse ns_parserr ns_skiprr;do
        awk -v fn="$fn" '$4=="FUNC" && $5=="GLOBAL" && $6=="DEFAULT" && $7!="UND" && $8==fn{n++} END{exit n!=1}' "$d/names"
    done
    awk '$3==128 && $4=="OBJECT" && $5=="GLOBAL" && $6=="DEFAULT" && $7!="UND" && $8=="_ns_flagdata"{n++} END{exit n!=1}' "$d/names"
done
python3 - "$core/libc.so" <<'PY'
import subprocess,sys
f=sys.argv[1]
syms=subprocess.check_output(["readelf","--dyn-syms","-W",f],text=True)
phdr=subprocess.check_output(["readelf","-lW",f],text=True)
symbol=next(line.split() for line in syms.splitlines() if line.strip().endswith(" _ns_flagdata"))
addr=int(symbol[1],16)
relro=next(line.split() for line in phdr.splitlines() if line.strip().startswith("GNU_RELRO "))
lo,extent=int(relro[2],16),int(relro[5],16)
assert lo<=addr and addr+128<=lo+extent
PY
grep -qx 'rows=17350' "$d/ref"
echo 'Memory-only record parsing: 17350 exact ordinary/guarded rows, pinned and owned static/PIC/COPY; strong ELF ABI, 128-byte constant in RELRO'
