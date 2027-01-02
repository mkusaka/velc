#!/usr/bin/env bash
set -euo pipefail
if [[ $(uname -m) == x86_64 ]]; then
    object=target/velc/wctype.o
else
    object=$WORK/run/objs/wctype.o
fi
for name in lookup find iswctype towlower towupper; do
    if [[ $name == lookup || $name == find ]]; then
        mapfile -t symbols < <(nm --defined-only "$object" | awk -v n="$name" '$NF ~ ("[0-9]" n "$" ) {print $NF}')
    else
        mapfile -t symbols < <(nm --defined-only "$object" | awk -v n="$name" '$NF==n {print $NF}')
    fi
    for symbol in "${symbols[@]}"; do
        printf 'WCTYPE-NATIVE %s %s %s\n' "$(uname -m)" "$name" "$symbol"
        objdump -drv "--disassemble=$symbol" "$object"
    done
done
