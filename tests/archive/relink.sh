#!/usr/bin/env bash
# relink.sh MUSL LIB: members joined by `ld -r` keep their unwind data, and that of a C++ program with them.
#
# A linker fills a gap between two parts of .eh_frame with zero bytes, and a zero word ends the table. So
# each part has to have a size that is a multiple of its alignment. crtbeginT.o gives the table to the
# unwinder from its begin to its end, so the program finds no frame behind a gap.
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
musl=$(realpath -- "$1") lib=$(realpath -- "$2")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"
g++ -std=c++17 -O1 -fno-pie -fno-stack-protector -c "$here/throw.cc" -o throw.o
begin=$(g++ -print-file-name=crtbeginT.o) end=$(g++ -print-file-name=crtend.o)
gcc=() ; for a in libstdc++.a libgcc.a libgcc_eh.a; do gcc+=("$(g++ -print-file-name=$a)"); done
printf 'ggggcaught\nggggcaught\n' >want
linkers=("ld")
if command -v ld.lld >/dev/null; then linkers+=("ld.lld"); fi
if rust=$(cd "$here" && rustc --print sysroot 2>/dev/null); then
    for f in "$rust"/lib/rustlib/*/bin/rust-lld; do [[ ! -x $f ]] || linkers+=("$f -flavor gnu"); done
fi
count=0 bad=0
wrong() { echo "WRONG $1"; bad=$((bad + 1)); }
for side in musl velc; do
    if [[ $side == musl ]]; then from=$musl/lib; else from=$lib; fi
    libc=$from/libc.a; [[ -e $libc ]] || libc=$from/libvelc.a
    for linker in "${linkers[@]}"; do
        read -r -a ld <<<"$linker"
        for how in none first last whole; do
            case $how in
            none) cp throw.o joined.o ;;
            # The frames of the program are behind those of the library, or before them.
            first) "${ld[@]}" -r -o joined.o -u pthread_create -u fopen -u getaddrinfo "$libc" throw.o ;;
            last) "${ld[@]}" -r -o joined.o -u pthread_create -u fopen -u getaddrinfo throw.o "$libc" ;;
            whole) "${ld[@]}" -r -o joined.o --whole-archive "$libc" --no-whole-archive throw.o ;;
            esac 2>log || { wrong "$side, $(basename "${ld[0]}"), $how: ld -r: $(head -n 2 log)"; continue; }
            count=$((count + 1))
            name="$side, $(basename "${ld[0]}"), $how"
            ends=$(readelf --debug-dump=frames joined.o 2>/dev/null | grep -c 'ZERO terminator' || true)
            [[ $ends == 0 ]] || wrong "$name: $ends ends in the middle of the unwind table"
            if ! "${ld[@]}" -static -z noexecstack -o program "$from/crt1.o" "$begin" joined.o --start-group "${gcc[@]}" "$libc" --end-group "$end" 2>log; then
                wrong "$name: no link: $(grep -Eo 'undefined (reference to|symbol:).*|relocation is not.*' log | sort -u | head -n 9 | tr '\n' ' ')"; continue
            fi
            code=0; ./program >out 2>err || code=$?
            if [[ $code != 0 ]] || ! cmp -s want out; then wrong "$name: exit $code, $(tr '\n' ' ' <out) $(head -n 2 err)"; fi
        done
    done
done
echo "relink: $count joined objects with ${#linkers[@]} linkers, $bad wrong"
((!bad))
