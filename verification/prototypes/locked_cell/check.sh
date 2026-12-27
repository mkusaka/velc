#!/usr/bin/env bash
# Prove the prototype, refuse wrong versions of it, and compare it with plain.rs. VERUS is the directory of Verus.
set -euo pipefail
here=$(realpath -- "$(dirname -- "$0")")
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
"$VERUS/verus" "$here/lib.rs" --crate-type=lib --crate-name=locked_cell --edition=2024
wrong() {
    mkdir "$work/$1"
    cp "$here"/*.rs "$work/$1"
    python3 - "$work/$1/$2" "$3" "$4" <<'P'
import pathlib, sys
path, right, bad = sys.argv[1:]
text = pathlib.Path(path).read_text()
assert text.count(right) == 1, right
pathlib.Path(path).write_text(text.replace(right, bad))
P
    if "$VERUS/verus" "$work/$1/lib.rs" --crate-type=lib --crate-name=locked_cell --edition=2024 >"$work/$1.log" 2>&1; then
        echo "FAIL $1 is accepted"
        exit 1
    fi
    echo "refused $1: $(grep -m1 '^error' "$work/$1.log")"
}
wrong start lib.rs 'next: 5, end: 900' 'next: 5, end: 3'
wrong rule lib.rs 'self.next <= self.end' 'true'
wrong left lib.rs 'range.next += 1;' 'range.end = 0;'
wrong twice lib.rs 'held.leave();' 'held.leave(); held.leave();'
wrong late lib.rs '    r
}' '    *held.state_mut() = Range { next: 0, end: 0 };
    r
}'
wrong unfree locked.rs 'if got {
                        vstd' 'if true {
                        vstd'
wrong open locked.rs '            at.word.give(Tracked(&mut s.word));
            proof { s.cell = Some(right); }' '            at.word.give(Tracked(&mut s.word));'
wrong other locked.rs 'cell: cell.id() }' 'cell: arbitrary() }'
for kind in verified plain; do
    flags=()
    [[ $kind == verified ]] || flags=(--cfg plain)
    rustc "$here/lib.rs" --crate-type=lib --crate-name=locked_cell --edition=2024 -Cpanic=abort -Copt-level=3 -Ccodegen-units=1 \
        --check-cfg='cfg(plain)' --extern "vstd=$VERUS/libvstd.rlib" -L "dependency=$VERUS" --emit=obj -o "$work/$kind.o" "${flags[@]}"
    objdump -d --no-show-raw-insn "$work/$kind.o" | sed 1,3d >"$work/$kind.txt"
done
cat "$work/verified.txt"
cmp "$work/verified.o" "$work/plain.o" && echo 'the same object as without proofs'
