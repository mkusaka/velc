#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
core=$(realpath "${1:?usage: check.sh CORE [UNCHANGED-S91-THREAD-OBJECT]}")
prior=
if [[ $# == 2 ]]; then prior=$(realpath "$2"); elif [[ $# != 1 ]]; then exit 2; fi
work=$(mktemp -d); trap 'rm -rf -- "$work"' EXIT
ar p "$core/libvelc.a" thread.o >"$work/thread.o"
for f in "$work/thread.o" "$MUSL_PREFIX/lib/libc.a"; do
    readelf -Ws "$f" | awk '
        $8=="__unmapself" && $7!="UND"{
            n++; if($3!=0||$4!="FUNC"||$5!="GLOBAL"||$6!="DEFAULT") bad=1
        }
        END{exit n!=1||bad}'
done
for f in "$core/libc.so" "$MUSL_SO"; do
    readelf -Ws "$f" | awk '
        $8=="__unmapself" && $7!="UND"{
            n++; if($3!=0||$4!="FUNC"||$5!="LOCAL"||$6!="DEFAULT") bad=1
        }
        END{exit n!=1||bad}'
    readelf --wide --dyn-syms "$f" | awk '$8=="__unmapself"{bad=1} END{exit bad}'
done
# Compare the complete shared section directly, and bind the exported
# symbol's offset to the existing straight-line, no-stack exit tail.
section=.text.__velc_unmap_exit
objcopy --dump-section "$section=$work/new.bin" "$work/thread.o" "$work/new.o"
printf '6caff34430d9917be244db4d66997ab20fbc492fb6cc2e801fdcf42a34f51abf  %s\n' "$work/new.bin" | sha256sum --check --quiet
if [[ -n $prior ]]; then
    objcopy --dump-section "$section=$work/old.bin" "$prior" "$work/old.o"
    cmp "$work/old.bin" "$work/new.bin"
fi
off=$(readelf -Ws "$work/thread.o" | awk '$8=="__unmapself"&&$7!="UND"{print $2}')
sec=$(objdump -h "$work/thread.o" | awk -v s="$section" '$2==s {print $4}')
python3 - "$work/new.bin" "$off" "$sec" <<'PY_BYTES'
import pathlib,sys
data=pathlib.Path(sys.argv[1]).read_bytes()
off=int(sys.argv[2],16)-int(sys.argv[3],16)
# mov eax,11; syscall; xor edi,edi; mov eax,60; syscall; ud2
tail=bytes.fromhex("b8 0b 00 00 00 0f 05 31 ff b8 3c 00 00 00 0f 05 0f 0b")
assert off>=6 and data[off:]==tail
# mov rdi,r8; mov rsi,r9: only the existing caller executes this prefix.
assert data[off-6:off]==bytes.fromhex("4c 89 c7 4c 89 ce")
PY_BYTES
echo 'PASS __unmapself static ownership, DSO locality and unchanged retirement section'
