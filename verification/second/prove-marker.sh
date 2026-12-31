#!/usr/bin/env bash
# Cold Aeneas/Lean proofs; keep out of the routine Prusti job.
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
        items=(Pending tag length_tag pack)
        crate=second_marker
        module=SecondMarker
        input=$tmp/rust/src/lib.rs
        ;;
    dns-exact|dns-sections)
        shipped=../../crates/velc-net_unit/src/wire_names.rs
        items=(octets skip)
        crate=dns_name
        module=DnsName
        input=$tmp/rust/src/wire_names.rs
        ;;
    regex-count-translate|regex-count-lean)
        shipped=../../crates/velc-regex/src/parse.rs
        items=(count)
        crate=regex_count
        module=RegexCount
        input=$tmp/rust/src/lib.rs
        ;;
    mb-resume)
        shipped=../../crates/velc-mb/src/lib.rs
        items=(Pending tag length_tag pack unpack)
        crate=second_marker
        module=SecondMarker
        input=$tmp/rust/src/lib.rs
        ;;
    decimal-steps)
        shipped=../../crates/velc-strtod/src/lib.rs
        items=(lexer_fraction_digit lexer_keep_digit lexer_drop_digit)
        crate=decimal_steps
        module=DecimalSteps
        input=$tmp/rust/src/lib.rs
        ;;
    tz-lean-number)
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
cat "$tmp/original.rs" >> "$input"
"$exporter" "$input" "${items[@]}" > "$tmp/input.rs"
cmp "$tmp/original.rs" "$tmp/input.rs"
if [[ $module == RegexCount ]]; then
    names=(BADBR accum byte_at)
    regex=../../crates/velc-regex/src
    {
        "$exporter" "$regex/standalone.rs" BADBR
        "$exporter" "$regex/bounds.rs" accum
        "$exporter" "$regex/chars.rs" byte_at
    } > "$tmp/helpers.rs"
    cat "$tmp/helpers.rs" >> "$input"
    "$exporter" "$input" "${items[@]}" "${names[@]}" > "$tmp/input.rs"
    cat "$tmp/original.rs" "$tmp/helpers.rs" > "$tmp/expected.rs"
    cmp "$tmp/expected.rs" "$tmp/input.rs"
fi
if [[ $scope == dns-sections ]]; then
    record_items=(get16 advance header_len record_start next_record skip)
    "$exporter" ../../crates/velc-net_unit/src/wire_records.rs "${record_items[@]}" > "$tmp/records.rs"
    "$exporter" ../../crates/velc-net_unit/src/wire.rs decode16 > "$tmp/wire.rs"
    printf 'mod wire;\nmod wire_records;\n' >> "$tmp/rust/src/lib.rs"
    cp "$tmp/wire.rs" "$tmp/rust/src/wire.rs"
    { printf 'use super::{wire::decode16, wire_names};\n'; cat "$tmp/records.rs"; } > "$tmp/rust/src/wire_records.rs"
    "$exporter" "$tmp/rust/src/wire.rs" decode16 > "$tmp/input.rs"
    cmp "$tmp/wire.rs" "$tmp/input.rs"
    "$exporter" "$tmp/rust/src/wire_records.rs" "${record_items[@]}" > "$tmp/input.rs"
    cmp "$tmp/records.rs" "$tmp/input.rs"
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
if [[ $scope == regex-count-translate ]]; then
    unset CARGO_TARGET_DIR
    (cd rust; "$tmp/aeneas/charon" cargo --preset=aeneas --dest-file="$tmp/$crate.llbc")
    aeneas/aeneas -backend lean -split-files "$crate.llbc"
    for file in Types.lean FunsExternal_Template.lean Funs.lean; do
        [[ ! -e $file ]] || cat "$file"
    done
    python3 - "$input" <<'PY'
from pathlib import Path
from sys import argv
p = Path(argv[1])
s = p.read_text()
old = 'n.map(|n| n as i32)'
assert s.count(old) == 1
p.write_text(s.replace(old, 'n.map(|_| 0)'))
PY
    "$exporter" "$input" "${items[@]}" "${names[@]}" > changed.rs
    if cmp -s "$tmp/expected.rs" changed.rs; then
        echo 'source comparison accepted a changed count' >&2
        exit 1
    else
        [[ $? == 1 ]]
    fi
    echo 'PASS count source comparison and extraction; no Lean proof run'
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
    if [[ $scope == tz-lean-number || $scope == regex-count-lean ]]; then
        aeneas/aeneas -backend lean -split-files "$crate.llbc"
        mkdir -p "$module"
        mv Types.lean Funs.lean "$module/"
        local model=tz-range.lean
        [[ $scope != regex-count-lean ]] || model=regex-option.lean
        cp "$here/$model" "$module/FunsExternal.lean"
        for part in Types FunsExternal Funs; do
            local file="$module/$part.lean"
            if grep -Ewn 'axiom|sorry' "$file"; then return 1; fi
            cat "$file"
            (cd "$backend"; lake env sh -c 'export LEAN_PATH="$1:$LEAN_PATH"; exec lean --root="$1" -o "$1/$2.olean" "$1/$2.lean"' _ "$tmp" "$module/$part")
        done
        return
    fi
    aeneas/aeneas -backend lean "$crate.llbc"
    if [[ $scope == dns-sections ]]; then
        # The pinned pretty-printer misaligns two branches of skip_loop.body.
        # Repair only their layout; changing any non-whitespace token is an error.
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
    grep -F 'error: unsolved goals' wrong.log
    grep -Fxq '⊢ False' wrong.log
    echo "PASS Lean rejected a false marker obligation: ${1##*/}"
}
translate
if [[ $scope == dns-sections || $scope == mb-resume || $scope == regex-count-lean ]]; then
    if [[ $scope == dns-sections ]]; then
        cat "$here/dns-name.lean" "$here/dns-name-grammar.lean" "$here/dns-records.lean" "$here/dns-sections.lean" > Check.lean
        theorems=(name_exact read_network_pair read_length advance_exact header_extent payload_extent section_exact)
    elif [[ $scope == regex-count-lean ]]; then
        cp "$here/regex-count.lean" Check.lean
        theorems=(count_exact)
    else
        cat "$here/mb-marker.lean" "$here/mb-resume.lean" > Check.lean
        theorems=(packed_marker packed_value packed_payload unpacked_payload resume_payload)
    fi
    prove "$tmp/Check.lean" | tee axioms.log
    for theorem in "${theorems[@]}"; do
        grep -Ex "'(_private\.Check\.[0-9]+\.)?$theorem' (does not depend on any axioms|depends on axioms: \[([[:space:]]*(propext|Quot\.sound|Classical\.choice),?)*\])" axioms.log
    done
    wrong_body() {
        local source=$1 expected=$2 old=$3 new=$4 anchor=$5 diagnostic=$6 line
        shift 6
        cp "$source" saved.rs
        python3 - "$source" "$old" "$new" <<'PY'
from pathlib import Path
from sys import argv
p = Path(argv[1])
s = p.read_text()
assert s.count(argv[2]) == 1
p.write_text(s.replace(argv[2], argv[3]))
PY
        "$exporter" "$source" "$@" > changed.rs
        if cmp -s "$expected" changed.rs; then
            echo "source comparison accepted: $anchor" >&2
            return 1
        else
            [[ $? == 1 ]]
        fi
        translate
        if prove "$tmp/Check.lean" > wrong.log 2>&1; then
            echo "Lean accepted: $anchor" >&2
            return 1
        fi
        cat wrong.log
        line=$(awk -v anchor="$anchor control" 'index($0, anchor) {print NR}' Check.lean)
        [[ $line =~ ^[0-9]+$ ]]
        grep -Eiq "Check\.lean:$line:[0-9]+: error: $diagnostic" wrong.log
        mv saved.rs "$source"
        echo "PASS source and Lean refused: $anchor"
    }
    if [[ $scope == dns-sections ]]; then
        wrong_body rust/src/wire.rs wire.rs '256*(a as u32)' '255*(a as u32)' \
            'word significance' 'scalar_tac failed to prove' decode16
        wrong_body rust/src/wire_records.rs records.rs 'if question {at=data;}' 'if question {at=name;}' \
            'question step' 'type mismatch' "${record_items[@]}"
    elif [[ $scope == regex-count-lean ]]; then
        wrong_body "$input" expected.rs 'if n <= 255' 'if n <= 256' \
            'count limit' 'scalar_tac failed to prove' "${items[@]}" "${names[@]}"
    else
        wrong_body "$input" original.rs 'let w=c|n|v;' 'let w=c|n|(v & 0x3fff);' \
            'pack payload' 'unsolved goals' "${items[@]}"
        wrong_body "$input" original.rs 'v:w&0x7fff' 'v:w&0x3fff' \
            'unpack mask' 'unsolved goals' "${items[@]}"
    fi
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
cp "$here/mb-marker.lean" Check.lean
prove "$tmp/Check.lean" | tee axioms.log
# Permit only Lean's standard foundations in the proved theorem.
for theorem in packed_marker packed_value; do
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
