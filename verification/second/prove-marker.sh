#!/usr/bin/env bash
# Cold Aeneas/Lean experiment; keep out of the routine Prusti job.
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")"
here=$PWD
scope=${1:-marker}
export CARGO_BUILD_JOBS=4 CARGO_TARGET_DIR=$PWD/source/target
cargo build --quiet --locked --manifest-path source/Cargo.toml
exporter=$CARGO_TARGET_DIR/debug/velc-second-source
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$tmp/rust/src" "$tmp/aeneas" "$tmp/lean"
case $scope in
    marker)
        shipped=../../crates/velc-mb/src/lib.rs
        items=(Pending tag length_tag pack push)
        crate=second_marker
        module=SecondMarker
        input=$tmp/rust/src/lib.rs
        ;;
    dns-name|dns-exact|dns-record-translate|dns-record-lean)
        shipped=../../crates/velc-net_unit/src/wire_names.rs
        items=(octets skip)
        crate=dns_name
        module=DnsName
        input=$tmp/rust/src/wire_names.rs
        ;;
    decimal-steps)
        shipped=../../crates/velc-strtod/src/lib.rs
        items=(lexer_fraction_digit lexer_keep_digit lexer_drop_digit)
        crate=decimal_steps
        module=DecimalSteps
        input=$tmp/rust/src/lib.rs
        ;;
    scanf-translate)
        shipped=../../crates/velc-stdio/src/wide_scan.rs
        items=(Source::accept Source::digit width_digit Spec Spec::parse)
        crate=scanf_directive
        module=ScanfDirective
        input=$tmp/rust/src/lib.rs
        ;;
    tz-translate|tz-lean-number)
        shipped=../../crates/velc-timezone/src/standalone.rs
        items=(digit TEXT number)
        crate=tz_number
        module=TzNumber
        input=$tmp/rust/src/lib.rs
        ;;
    tzif-lean)
        shipped=../../crates/velc-timezone/src/tzif.rs
        items=(capacity r_guard read_be)
        crate=tzif_word
        module=TzifWord
        input=$tmp/rust/src/lib.rs
        ;;
    *) echo "unknown Lean proof scope: $scope" >&2; exit 2 ;;
esac
"$exporter" "$shipped" "${items[@]}" > "$tmp/original.rs"
printf '#![no_std]\n#![forbid(unsafe_code)]\n' > "$tmp/rust/src/lib.rs"
if [[ $module == DnsName ]]; then
    printf 'mod wire_names;\n' >> "$tmp/rust/src/lib.rs"
fi
if [[ $scope == scanf-translate ]]; then
    {
        cat scanf-source.rs.in
        "$exporter" "$shipped" Source::accept Source::digit
        printf '}\n'
        "$exporter" "$shipped" width_digit Spec
        printf 'impl Spec {\n'
        "$exporter" "$shipped" Spec::parse
        printf '}\n'
    } >> "$input"
else
    cat "$tmp/original.rs" >> "$input"
fi
"$exporter" "$input" "${items[@]}" > "$tmp/input.rs"
cmp "$tmp/original.rs" "$tmp/input.rs"
if [[ $scope == dns-record-* ]]; then
    record_items=(get16 advance header_len record_start next_record skip)
    records=../../crates/velc-net_unit/src/wire_records.rs
    "$exporter" "$records" "${record_items[@]}" > "$tmp/records.rs"
    printf 'mod wire;\nmod wire_records;\n' >> "$tmp/rust/src/lib.rs"
    "$exporter" ../../crates/velc-net_unit/src/wire.rs decode16 > "$tmp/wire.rs"
    cp "$tmp/wire.rs" "$tmp/rust/src/wire.rs"
    "$exporter" "$tmp/rust/src/wire.rs" decode16 > "$tmp/checked.rs"
    cmp "$tmp/wire.rs" "$tmp/checked.rs"
    { printf 'use super::{wire::decode16, wire_names};\n'; cat "$tmp/records.rs"; } > "$tmp/rust/src/wire_records.rs"
    "$exporter" "$tmp/rust/src/wire_records.rs" "${record_items[@]}" > "$tmp/checked.rs"
    cmp "$tmp/records.rs" "$tmp/checked.rs"
fi
printf '[package]\nname = "%s"\nversion = "0.0.0"\nedition = "2024"\n' "$crate" > "$tmp/rust/Cargo.toml"
cd "$tmp"
fetch() {
    curl --proto '=https' --proto-redir '=https' -fsSL --retry 2 "$1" -o "$3"
    printf '%s  %s\n' "$2" "$3" | sha256sum --check
}
fetch https://github.com/AeneasVerif/aeneas/releases/download/nightly-2026.12.30-f06cd91/aeneas-linux-x86_64.tar.gz \
    5039f442ff240f65292db8ffa988defba39cd82ebdbc8c4be488c82816339c08 aeneas.tgz
tar xzf aeneas.tgz -C aeneas
if [[ $scope == *-translate ]]; then
    unset CARGO_TARGET_DIR
    (cd rust; "$tmp/aeneas/charon" cargo --preset=aeneas --dest-file="$tmp/$crate.llbc")
    if [[ $scope == tz-translate ]]; then
        aeneas/aeneas -backend lean -split-files "$crate.llbc"
        cat Types.lean FunsExternal_Template.lean Funs.lean
    else
        aeneas/aeneas -backend lean "$crate.llbc"
        cat "$module.lean"
    fi
    if [[ $scope == dns-record-translate ]]; then
        input=$tmp/rust/src/wire_records.rs
        items=("${record_items[@]}")
        cp "$tmp/records.rs" "$tmp/original.rs"
    fi
    python3 - "$input" "$scope" <<'PY'
from pathlib import Path
from sys import argv
p = Path(argv[1])
old, new = {
    'dns-record-translate': ('if question {at=data;}', 'if question {at=name;}'),
    'scanf-translate': ('width=width_digit(width,d);', 'width=0;'),
    'tz-translate': ('48..=57', '48..=56'),
}[argv[2]]
s = p.read_text()
assert s.count(old) == 1
p.write_text(s.replace(old, new))
PY
    "$exporter" "$input" "${items[@]}" > "$tmp/wrong-input.rs"
    if cmp -s "$tmp/original.rs" "$tmp/wrong-input.rs"; then
        echo 'source comparison accepted a changed scanner' >&2
        exit 1
    else
        [[ $? == 1 ]]
    fi
    echo 'PASS translated matched source; comparator refused a changed scanner (no theorem)'
    exit
fi
fetch https://github.com/leanprover/lean4/releases/download/v4.38.0-rc2/lean-4.38.0-rc2-linux.tar.zst \
    b812fbdacc61221f732a61f451e5a67a334e271a634272d4fca2f537a2e4f84a lean.tar.zst
tar xf lean.tar.zst -C lean --strip-components=1
export PATH="$tmp/lean/bin:$PATH"
backend=$tmp/aeneas/backends/lean
[[ $(<"$backend/lean-toolchain") == leanprover/lean4:v4.38.0-rc2 ]]
(cd "$backend"; lake exe cache get)
unset CARGO_TARGET_DIR
translate() {
    (cd rust; "$tmp/aeneas/charon" cargo --preset=aeneas --dest-file="$tmp/$crate.llbc")
    if [[ $scope == tz-lean-number ]]; then
        aeneas/aeneas -backend lean -split-files "$crate.llbc"
        mkdir -p "$module"
        mv Types.lean Funs.lean "$module/"
        cp "$here/tz-range.lean" "$module/FunsExternal.lean"
        for part in Types FunsExternal Funs; do
            local file="$module/$part.lean"
            if grep -Ewn 'axiom|sorry' "$file"; then return 1; fi
            cat "$file"
            (cd "$backend"; lake env sh -c 'export LEAN_PATH="$1:$LEAN_PATH"; exec lean --root="$1" -o "$1/$2.olean" "$1/$2.lean"' _ "$tmp" "$module/$part")
        done
        return
    fi
    aeneas/aeneas -backend lean "$crate.llbc"
    if [[ $scope == dns-record-lean ]]; then
        # The pinned pretty-printer misaligns the final let/return in this match.
        # Normalize layout only; require the exact same non-whitespace tokens.
        python3 - "$module.lean" <<'PY'
from pathlib import Path
import re
from sys import argv
p = Path(argv[1])
s = p.read_text()
pat = r'^([ ]*)(then|\| some «end» =>) (let [^\n]+)\n[ ]+(ok \(cont [^\n]+)$'
start = s.index('\ndef wire_records.skip_loop.body\n')
end = s.index('\n/--', start)
body, count = re.subn(pat, r'\1\2\n\1  \3\n\1  \4', s[start:end], flags=re.M)
t = s[:start] + body + s[end:]
assert count == 2 and s.split() == t.split()
p.write_text(t)
PY
    fi
    if grep -nw sorry "$module.lean"; then return 1; fi
    cat "$module.lean"
    (cd "$backend"; lake env lean --root="$tmp" -o "$tmp/$module.olean" "$tmp/$module.lean")
}
prove() {
    (cd "$backend"; lake env sh -c 'export LEAN_PATH="$1:$LEAN_PATH"; exec lean -DwarningAsError=true --root="$1" "$2"' _ "$tmp" "$1")
}
wrong() {
    if prove "$1" > wrong.log 2>&1; then
        echo "accepted wrong meaning: $1" >&2
        return 1
    fi
    cat wrong.log
    if [[ $scope == dns-name ]]; then
        local line
        line=$(awk '/simp \[StepFits, EndFits, Fits\]; scalar_tac/ { print NR; exit }' "$1")
        grep -Eq "$1:$line:[0-9]+: error: scalar_tac failed to prove" wrong.log
    else
        grep -Eiq 'unsolved goals|tactic .* failed' wrong.log
    fi
    echo "PASS Lean rejected: ${1##*/}"
}
translate
if [[ $scope == dns-record-lean ]]; then
    cat "$here/dns-name.lean" "$here/dns-name-grammar.lean" "$here/dns-records.lean" > Check.lean
    prove "$tmp/Check.lean" | tee axioms.log
    for theorem in name_exact read_network_pair read_length advance_exact header_extent payload_extent; do
        grep -Ex "'(_private\.Check\.[0-9]+\.)?$theorem' (does not depend on any axioms|depends on axioms: \[([[:space:]]*(propext|Quot\.sound|Classical\.choice),?)*\])" axioms.log
    done
    python3 - <<'PY'
from pathlib import Path
p = Path('rust/src/wire.rs')
s = p.read_text()
assert s.count('256*(a as u32)') == 1
p.write_text(s.replace('256*(a as u32)', '255*(a as u32)'))
PY
    "$exporter" "$tmp/rust/src/wire.rs" decode16 > "$tmp/wrong-input.rs"
    if cmp -s "$tmp/wire.rs" "$tmp/wrong-input.rs"; then
        echo 'source comparison accepted a changed network word' >&2
        exit 1
    else
        [[ $? == 1 ]]
    fi
    translate
    if prove "$tmp/Check.lean" > wrong.log 2>&1; then
        echo 'Lean accepted a changed network word' >&2
        exit 1
    fi
    cat wrong.log
    line=$(awk '/scalar_tac -- word significance control/ {print NR}' Check.lean)
    [[ $line =~ ^[0-9]+$ ]]
    grep -Eq "Check\.lean:$line:[0-9]+: error: scalar_tac failed to prove" wrong.log
    echo 'PASS source and Lean refused the changed network word significance'
    exit
fi
if [[ $scope == tz-lean-number ]]; then
    cp "$here/tz-number.lean" Check.lean
    prove "$tmp/Check.lean" | tee axioms.log
    for theorem in ascii_digit exact_tz_number; do
        grep -Ex "'$theorem' (does not depend on any axioms|depends on axioms: \[([[:space:]]*(propext|Quot\.sound|Classical\.choice),?)*\])" axioms.log
    done
    python3 - <<'PY'
from pathlib import Path
p = Path('rust/src/lib.rs')
s = p.read_text()
assert s.count('n*10+d') == 1
p.write_text(s.replace('n*10+d', 'n*9+d'))
PY
    "$exporter" "$input" "${items[@]}" > "$tmp/wrong-input.rs"
    if cmp -s "$tmp/original.rs" "$tmp/wrong-input.rs"; then
        echo 'source comparison accepted a changed TZ radix' >&2
        exit 1
    else
        [[ $? == 1 ]]
    fi
    translate
    if prove "$tmp/Check.lean" > wrong.log 2>&1; then
        echo 'Lean accepted a changed TZ radix' >&2
        exit 1
    fi
    cat wrong.log
    line=$(awk '/scalar_tac -- radix control/ {print NR}' Check.lean)
    [[ $line =~ ^[0-9]+$ ]]
    grep -Eq "Check\.lean:$line:[0-9]+: error: scalar_tac failed to prove" wrong.log
    echo 'PASS source and Lean refused the changed TZ radix'
    exit
fi
if [[ $scope == decimal-steps ]]; then
    cp "$here/decimal-steps.lean" Check.lean
    prove "$tmp/Check.lean" | tee axioms.log
    for theorem in after_radix kept_digit dropped_digit; do
        grep -Ex "'$theorem' (does not depend on any axioms|depends on axioms: \[([[:space:]]*(propext|Quot\.sound|Classical\.choice),?)*\])" axioms.log
    done
    python3 - <<'PY'
from pathlib import Path
p = Path('rust/src/lib.rs')
s = p.read_text()
assert s.count('sticky | (digit!=0)') == 1
p.write_text(s.replace('sticky | (digit!=0)', 'sticky & (digit!=0)'))
PY
    "$exporter" "$input" "${items[@]}" > "$tmp/wrong-input.rs"
    if cmp -s "$tmp/original.rs" "$tmp/wrong-input.rs"; then
        echo 'source comparison accepted a changed decimal sticky bit' >&2
        exit 1
    else
        [[ $? == 1 ]]
    fi
    translate
    if prove "$tmp/Check.lean" > wrong.log 2>&1; then
        echo 'accepted a scanner that drops nonzero-tail information' >&2
        exit 1
    fi
    cat wrong.log
    awk '
        /^theorem dropped_digit / { start = NR }
        /^#print / && !end { end = NR }
        END { if (start && end) print start, end }
    ' Check.lean > wrong-span
    read -r low high < wrong-span
    awk -F: -v low="$low" -v high="$high" '
        /Check\.lean:[0-9]+:[0-9]+: error: unsolved goals/ && low <= $2 && $2 < high { found = 1 }
        END { exit !found }
    ' wrong.log
    echo 'PASS source and Lean refused the changed decimal sticky bit'
    exit
fi
if [[ $scope == tzif-lean ]]; then
    cp "$here/tzif-guard.lean" Check.lean
    prove "$tmp/Check.lean" | tee axioms.log
    for theorem in guard_four guard_eight decode_network_word; do
        grep -Ex "'$theorem' (does not depend on any axioms|depends on axioms: \[([[:space:]]*(propext|Quot\.sound|Classical\.choice),?)*\])" axioms.log
    done
    wrong_word() {
        local line
        { printf '#![no_std]\n#![forbid(unsafe_code)]\n'; cat "$tmp/original.rs"; } > "$input"
        python3 - "$1" "$2" <<'PY'
from pathlib import Path
from sys import argv
p = Path('rust/src/lib.rs')
s = p.read_text()
old, new = argv[1:]
assert s.count(old) == 1
p.write_text(s.replace(old, new))
PY
        "$exporter" "$input" "${items[@]}" > "$tmp/wrong-input.rs"
        if cmp -s "$tmp/original.rs" "$tmp/wrong-input.rs"; then
            echo "source comparison accepted a changed TZif word: $3" >&2
            return 1
        else
            [[ $? == 1 ]]
        fi
        translate
        if prove "$tmp/Check.lean" > wrong.log 2>&1; then
            echo "Lean accepted a wrong TZif word: $3" >&2
            return 1
        fi
        cat wrong.log
        line=$(awk -v anchor="$3 control" 'index($0, anchor) {print NR}' Check.lean)
        [[ $line =~ ^[0-9]+$ ]]
        grep -Eq "Check\.lean:$line:[0-9]+: error: scalar_tac failed to prove" wrong.log
        echo "PASS source and Lean refused the changed TZif $3"
    }
    wrong_word 'if a>bound' 'if a>=bound' 'guard boundary'
    wrong_word 'acc=acc*256' 'acc=acc*255' 'byte significance'
    exit
fi
if [[ $scope == dns-exact ]]; then
    cat "$here/dns-name.lean" "$here/dns-name-grammar.lean" > Check.lean
    prove "$tmp/Check.lean" | tee axioms.log
    grep -Ex "'name_exact' (does not depend on any axioms|depends on axioms: \[([[:space:]]*(propext|Quot\.sound|Classical\.choice),?)*\])" axioms.log
    python3 - <<'PY'
from pathlib import Path
p = Path('rust/src/wire_names.rs')
s = p.read_text()
assert s.count('if f>=192{') == 1
p.write_text(s.replace('if f>=192{', 'if f>=193{'))
PY
    "$exporter" "$input" "${items[@]}" > "$tmp/wrong-input.rs"
    if cmp -s "$tmp/original.rs" "$tmp/wrong-input.rs"; then
        echo 'source comparison accepted a changed DNS pointer threshold' >&2
        exit 1
    else
        [[ $? == 1 ]]
    fi
    translate
    if prove "$tmp/Check.lean" > wrong.log 2>&1; then
        echo 'accepted the wrong DNS label threshold' >&2
        exit 1
    fi
    cat wrong.log
    line=$(awk '/have lo : b.val < 192 := by scalar_tac/ {print NR}' Check.lean)
    [[ $line =~ ^[0-9]+$ ]]
    grep -Eq "Check\.lean:$line:[0-9]+: error: scalar_tac failed to prove" wrong.log
    echo 'PASS source and Lean refused the changed DNS pointer threshold'
    exit
fi
if [[ $scope == dns-name ]]; then
    cp "$here/dns-name.lean" Check.lean
    prove "$tmp/Check.lean" | tee axioms.log
    for theorem in name_octets name_body_fits name_skip_fits; do
        grep -Ex "'$theorem' (does not depend on any axioms|depends on axioms: \[([[:space:]]*(propext|Quot\.sound|Classical\.choice),?)*\])" axioms.log
    done
    python3 - <<'PY'
from pathlib import Path
text = Path('Check.lean').read_text()
old = 'p.val < q.val ∧'
assert text.count(old) == 1
Path('WrongSpec.lean').write_text(text.replace(old, 'p.val + 1 < q.val ∧'))
PY
    wrong "$tmp/WrongSpec.lean"
    python3 - <<'PY'
from pathlib import Path
p = Path('rust/src/wire_names.rs')
text = p.read_text()
old = 'if f==0 {return Some(pos+1);}'
assert text.count(old) == 1
p.write_text(text.replace(old, 'if f==0 {return Some(pos);}'))
PY
    "$exporter" "$input" "${items[@]}" > "$tmp/wrong-input.rs"
    if cmp -s "$tmp/original.rs" "$tmp/wrong-input.rs"; then
        echo 'source comparison accepted a changed DNS name terminator step' >&2
        exit 1
    else
        [[ $? == 1 ]]
    fi
    echo 'PASS source comparison refused the changed DNS name terminator step'
    translate
    wrong "$tmp/Check.lean"
    exit
fi
cp "$here/mb-marker.lean" Check.lean
prove "$tmp/Check.lean" | tee axioms.log
# Permit only Lean's standard foundations in the proved theorem.
for theorem in packed_marker packed_value push_value; do
    grep -Ex "'$theorem' (does not depend on any axioms|depends on axioms: \[([[:space:]]*(propext|Quot\.sound|Classical\.choice),?)*\])" axioms.log
done
python3 - <<'PY'
from pathlib import Path
p = Path('Check.lean')
s = p.read_text()
assert s.count('w.bv.getLsbD 31 = true') == 1
Path('WrongSpec.lean').write_text(s.replace('w.bv.getLsbD 31 = true', 'w.bv.getLsbD 31 = false'))
PY
wrong "$tmp/WrongSpec.lean"
python3 - <<'PY'
from pathlib import Path
p = Path('rust/src/lib.rs')
s = p.read_text()
assert s.count('let w=c|n|v;') == 1
p.write_text(s.replace('let w=c|n|v;', 'let w=(c|n|v)&0x7fffffff;'))
PY
translate
wrong "$tmp/Check.lean"
{ printf '#![no_std]\n#![forbid(unsafe_code)]\n'; cat "$tmp/original.rs"; } > "$tmp/rust/src/lib.rs"
python3 - <<'PY'
from pathlib import Path
p = Path('rust/src/lib.rs')
s = p.read_text()
assert s.count('v.wrapping_mul(64)') == 1
p.write_text(s.replace('v.wrapping_mul(64)', 'v.wrapping_mul(65)'))
PY
translate
if prove "$tmp/Check.lean" > wrong.log 2>&1; then
    echo 'accepted changed radix' >&2
    exit 1
fi
cat wrong.log
line=$(awk '/^  omega$/ {print NR}' Check.lean)
grep -Eq "Check\.lean:$line:[0-9]+: error: omega could not prove" wrong.log
echo 'PASS Lean rejected the changed radix at push_value'
