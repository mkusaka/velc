#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
d=$(realpath "${1:-target/velc}")
s=$(mktemp -d)
trap 'rm -rf -- "$s"' EXIT
"$MUSL_PREFIX/bin/musl-gcc" -fPIE -O2 -Wall -Wextra -Werror -c tests/fmodeflags/fixture.c -o "$s/common.o"
for owner in velc musl; do
    dir=$d; archive=$d/libvelc.a; so=$d/libc.so
    if [[ $owner == musl ]]; then
        dir=$MUSL_PREFIX/lib; archive=$dir/libc.a; so=$MUSL_SO
    fi
    readelf -Ws "$archive" | awk '$4=="FUNC" && $5=="GLOBAL" && $6=="DEFAULT" && $7!="UND" && $8=="__fmodeflags"{n++} END{exit n!=1}'
    readelf -Ws "$so" | awk '$4=="FUNC" && $5=="LOCAL" && $6=="DEFAULT" && $7!="UND" && $8=="__fmodeflags"{n++} END{exit n!=1}'
    readelf --dyn-syms -W "$so" | awk '$8=="__fmodeflags"{n++} END{exit n!=0}'
    ld -static -z noexecstack -o "$s/$owner" "$dir/crt1.o" "$s/common.o" "$archive"
    env -i "$s/$owner" >"$s/$owner.out"
done
cmp "$s/musl.out" "$s/velc.out"
cat "$s/velc.out"
