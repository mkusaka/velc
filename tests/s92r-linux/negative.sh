#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
out=$(mktemp -d); trap 'rm -rf -- "$out"' EXIT
kinds=(prctl personality)
# Only x86-64 has arch_prctl.
if [[ $(uname -m) == x86_64 ]]; then kinds=(prctl arch_prctl personality); fi
for k in "${kinds[@]}"; do
    d="$out/$k"
    mkdir "$d"
    cp "$ROOT/crates/velc-linux/src/"*.rs "$d/"
    line=$(python3 - "$d/checks.rs" "$k" <<'PY_MUT'
import pathlib, sys
p = pathlib.Path(sys.argv[1])
kind = sys.argv[2]
spec, old, new = {
    "prctl": ("[157usize, option as usize, a, b, c, d]", "[157, option as usize, a, b, c, d]", "[156, option as usize, a, b, c, d]"),
    "arch_prctl": ("[158usize, option as usize, arg]", "[158, option as usize, arg]", "[158, option as usize, (arg as u32) as usize]"),
    "personality": ("[135usize, persona]", "[135, persona]", "[135, (persona as u32) as usize]"),
}[kind]
s = p.read_text()
assert s.count(spec) == s.count(old) == 1 and new not in s
p.write_text(s.replace(old, new))
print(s.count("\n", 0, s.index(spec)) + 1)
PY_MUT
)
    rc=0
    verus --compile --crate-name velc_linux --crate-type lib --edition 2024       -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1       --emit obj -D warnings --multiple-errors 0 "$d/standalone.rs" -o "$d/mutant.o" >"$d/log" 2>&1 || rc=$?
    if [[ $rc != 1 || -e "$d/mutant.o" ]] ||
       ! grep -Fq 'error: postcondition not satisfied' "$d/log" ||
       ! grep -Fq "$d/checks.rs:$line:" "$d/log" ||
       [[ $(grep -Ec '^error: ' "$d/log") != 2 ]] ||
       ! grep -Eq '^error: aborting due to 1 previous error$' "$d/log"; then
        cat "$d/log" >&2
        exit 1
    fi
    printf "mutation=%s exit=%s object=absent\n" "$k" "$rc"
    cat "$d/log"
done
echo 'PASS Linux prctl syscall selector and both LP64 width mutations rejected without object'
