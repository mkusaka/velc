#!/usr/bin/env bash
# Programs with a unit that was cut into members do the same as with the whole unit.
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"
cp "$here/../../rust-toolchain.toml" .
gcc -E -P "$here/part.S" -o part.s
PART=$work/part.s rustc --crate-type=lib --emit=obj -o part.o "$here/part.rs"
python3 - "$here/../../tools" <<'PY'
import pathlib, sys
sys.path.insert(0, sys.argv[1])
import split_unit
members = split_unit.split("part", pathlib.Path("part.o").read_bytes())
assert {"part-first.o", "part-second.o", "part-third.o"} <= members.keys(), members.keys()
for name, data in members.items():
    pathlib.Path(name).write_bytes(data)
PY
ar crsD cut.a part-*.o
code=0
while read -r name want; do
    gcc -DSTART="$name" -c "$here/start.S" -o start.o
    for unit in part.o cut.a; do
        gcc -static -nostdlib -no-pie start.o "$unit" -o program
        got=0
        ./program || got=$?
        if [[ $got != "$want" ]]; then echo "archive split: $name with $unit gives $got, not $want"; code=1; fi
    done
done <<'EOF'
first 1
second 2
third 3
EOF
((code)) || echo "archive split: the members do the same as the unit"
exit $code
