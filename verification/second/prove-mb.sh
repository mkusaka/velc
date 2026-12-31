#!/usr/bin/env bash
# Development only: the generated crate and verifier never enter a shipped build.
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")"
export CARGO_BUILD_JOBS=4 CARGO_TARGET_DIR=$PWD/source/target
cargo test --quiet --locked --manifest-path source/Cargo.toml
cargo build --quiet --locked --manifest-path source/Cargo.toml
exporter=$CARGO_TARGET_DIR/debug/velc-second-source
shipped=../../crates/velc-mb/src/lib.rs
scope=${1:-leaves}
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
stage() {
    printf '#![no_std]\n#![forbid(unsafe_code)]\n'
    for name in two three; do
        cat "mb-$name.attrs"
        "$exporter" "$shipped" "$name"
    done
}
same_mb_source() {
    "$exporter" --prusti "$1" two three > "$tmp/proof-fns.rs" || return 2
    cmp -s "$tmp/shipped-fns.rs" "$tmp/proof-fns.rs"
}
case $scope in
    decode)
        # Aeneas/Lean checks the imported contracts on the same Rust input.
        # Failure of a theorem or a control stops this run.
        marker_source=$(sha256sum "$shipped")
        bash prove-marker.sh
        printf '%s\n' "$marker_source" | sha256sum --check
        python3 stage-decode.py "$exporter" "$shipped" "$tmp/checked.rs"
        ;;
    dns-windows)
        python3 stage-dns-windows.py "$exporter" "$tmp/checked.rs"
        ;;
    dns-fields)
        python3 stage-dns-fields.py "$exporter" "$tmp/checked.rs"
        ;;
    dns-traversal)
        names_source=$(sha256sum ../../crates/velc-net_unit/src/wire_names.rs)
        bash prove-marker.sh dns-name
        printf '%s\n' "$names_source" | sha256sum --check
        python3 stage-dns-fields.py "$exporter" "$tmp/checked.rs" traversal
        ;;
    dns-records-exact)
        python3 stage-dns-fields.py "$exporter" "$tmp/checked.rs" exact
        ;;
    formats|readers|fnmatch-special|exponent|decimal-small|regex-count|catalogue|tzif|scanf-spec|scanf-set|tz-number)
        python3 stage-formats.py "$exporter" "$tmp/checked.rs" "$scope"
        ;;
    regex-digit)
        "$exporter" ../../crates/velc-regex/src/bounds.rs accum > "$tmp/shipped-fns.rs"
        { printf '#![no_std]\n#![forbid(unsafe_code)]\n'; cat regex-digit.attrs "$tmp/shipped-fns.rs"; } > "$tmp/checked.rs"
        "$exporter" --prusti "$tmp/checked.rs" accum > "$tmp/proof-fns.rs"
        cmp "$tmp/shipped-fns.rs" "$tmp/proof-fns.rs"
        echo 'PASS repeat digit input matches shipped Rust'
        ;;
    leaves)
        stage > "$tmp/checked.rs"
        "$exporter" "$shipped" two three > "$tmp/shipped-fns.rs"
        same_mb_source "$tmp/checked.rs"
        echo 'PASS checked Rust matches shipped two and three'
        ;;
    *) echo "unknown proof scope: $scope" >&2; exit 2 ;;
esac

cd "$tmp"
archive=prusti-release-ubuntu-latest.zip
curl --proto '=https' --proto-redir '=https' -fsSL --retry 2 \
    "https://github.com/prusti/prusti/releases/download/v-2026-11-27-1309/$archive" -o "$archive"
printf '%s  %s\n' a76ae301b8184cfaf01e76f36cca858fc45bffa97f7eb22da84061242c104af4 "$archive" | sha256sum --check
unzip -q "$archive" -d prusti
export JAVA_HOME=${JAVA_HOME_17_X64:-${JAVA_HOME:?}}
compiler=$PWD/prusti/prusti-rustc
rustup toolchain install nightly-2026-08-15 --profile minimal --component rustc-dev --no-self-update
export PRUSTI_CHECK_OVERFLOWS=true
check() {
    "$compiler" --edition=2024 --crate-type=lib --crate-name=second_mb -A dead_code "$1"
}
if [[ $scope == decode ]]; then
    export PRUSTI_ENCODE_BITVECTORS=true
fi
check checked.rs
if [[ $scope == decode ]]; then
    echo 'PASS decoder contracts, using Lean-checked pack and push contracts'
else
    echo "PASS verified $scope"
fi

wrong() {
    local name=$1 old=$2 new=$3 anchor=${4:-} condition=${5:-postcondition}
    python3 - "$name" "$old" "$new" <<'PY'
from pathlib import Path
from sys import argv

name, old, new = argv[1:]
text = Path('checked.rs').read_text()
if text.count(old) != 1:
    raise SystemExit(f'stale proof control: {name}')
Path(f'{name}.rs').write_text(text.replace(old, new))
PY
    if [[ $name == two_body ]]; then
        if same_mb_source "$name.rs"; then
            echo 'source check accepted a changed annotated body' >&2
            return 1
        else
            # Only a real byte difference counts; exporter and I/O errors do not.
            [[ $? == 1 ]]
        fi
        echo 'PASS annotated source comparison refused the changed body'
    fi
    if [[ $name == regex_digit_body ]]; then
        "$exporter" --prusti "$name.rs" accum > "$tmp/proof-fns.rs"
        if cmp -s "$tmp/shipped-fns.rs" "$tmp/proof-fns.rs"; then
            echo 'source check accepted a changed repeat digit boundary' >&2
            return 1
        else
            [[ $? == 1 ]]
        fi
        echo 'PASS source comparison refused the changed repeat digit boundary'
    fi
    if check "$name.rs" > "$name.log" 2>&1; then
        echo "wrong version passed: $name" >&2
        return 1
    fi
    cat "$name.log"
    local line suffix=' might not hold'
    if [[ $condition == 'loop invariant' ]]; then
        suffix+=' after a loop iteration that preserves the loop condition'
    fi
    if [[ -n $anchor ]]; then
        line=$(awk -v clause="$anchor" 'index($0, clause) { print NR }' "$name.rs")
    else
        line=$(awk -v fn="${name%_*}" '
            /^#\[prusti_contracts::ensures\(/ { post = NR }
            $1 == "fn" && $2 == fn { print post; exit }
        ' "$name.rs")
    fi
    [[ $line =~ ^[0-9]+$ ]]
    awk -v span="$name.rs:$line:" -v condition="$condition$suffix" '
        index($0, "error: [Prusti: verification error] " condition) == 1 { post = 1; next }
        post { if ($1 == "-->" && index($2, span) == 1) found = 1; post = 0 }
        END { exit !found }
    ' "$name.log"
    echo "PASS proof refused at its $condition: $name"
}
case $scope in
    decode)
        wrong decode_body $'if n==0 {\n        return (MORE,0);' $'if n==0 {\n        return (MORE,1);' '#[prusti_contracts::ensures(result.0 == MORE'
        wrong decode_spec 'result.0 <= 4' 'result.0 <= 2' '#[prusti_contracts::ensures(result.0 < MORE'
        wrong decode_read 'let c=src.item(i);' 'let c=src.item(n);' '        let c=src.item(n);' precondition
        wrong decode_payload 'return (4,last.v);' 'return (4,0);' '#[prusti_contracts::ensures(4 <= src.0.len()'
        ;;
    dns-windows)
        wrong dns_name_body 'k<=n-p' 'k<n-p' '#[prusti_contracts::ensures(result == (p as u128'
        wrong dns_record_spec 'end as u128 == at as u128 + len as u128' 'end as u128 == at as u128 + len as u128 + 1' '#[prusti_contracts::ensures(match result { Some(end) =>'
        ;;
    dns-fields)
        wrong dns_header_body 'Header{id,flags,counts:[a,b,c,d]}' 'Header{id:flags,flags:id,counts:[a,b,c,d]}' '#[prusti_contracts::ensures(match result { Some(h)'
        wrong dns_header_spec 'None => s.len() < 12' 'None => s.len() < 11' '#[prusti_contracts::ensures(match result { Some(h)'
        ;;
    dns-traversal)
        wrong dns_records_body $'\n    Some(at)\n}' $'\n    Some(start)\n}' '#[prusti_contracts::ensures(match result { Some(end) => (count'
        ;;
    dns-records-exact)
        wrong dns_exact_records_body $'\n    Some(at)\n}' $'\n    Some(start)\n}' '#[prusti_contracts::ensures(result === record_end'
        ;;
    formats)
        wrong printf_literal_body "if b==0 || b==b'%'" "if b==0 || b==b'#'" 'body_invariant!(forall(|k: usize| k < i' 'loop invariant'
        wrong scanf_width_spec 'w == 214748364 && d >= 7' 'w == 214748364 && d >= 8' '#[prusti_contracts::ensures((result == i32::MAX'
        ;;
    readers)
        wrong fnmatch_closing_body 'observed(p,j+1)==93' 'observed(p,j+1)==94' 'body_invariant!(forall(|q: usize| start <= q && q < j' 'loop invariant'
        wrong tz_skip_spec 'else { i+1 })' 'else { i })' '#[prusti_contracts::ensures(result == if i == s.len()'
        wrong tzif_kind_spec 'result == b[l.ids0+k] as usize' 'result == b[l.ids0+k] as usize + 1' '#[prusti_contracts::ensures(result == b[l.ids0+k]'
        wrong catalog_records_body 'count<=cap' 'count<cap' '#[prusti_contracts::ensures(result == (start as u128'
        ;;
    exponent)
        wrong exponent_value_body $'    (v,p)\n}' $'    (v+1,p)\n}' '#[prusti_contracts::ensures(result.0 == magnitude'
        ;;
    fnmatch-special)
        wrong fnmatch_kind_body 'Some((kind, j))' "Some((b'=', j))" '#[prusti_contracts::ensures(match result {'
        ;;
    decimal-small)
        wrong decimal_small_body 'if next>16777216' 'if next>16777217' '#[prusti_contracts::ensures(match result { Some((value, end))'
        ;;
    scanf-set)
        wrong scanf_set_body 'if c==93 {return Some(set);}' 'if c==94 {return Some(set);}' 'body_invariant!(forall(|j: usize| search(' 'loop invariant'
        ;;
    scanf-spec)
        wrong scanf_plain_body "code=if code==b'S' {b's'} else {b'c'};" "code=if code==b'S' {b'c'} else {b's'};" '#[prusti_contracts::ensures(plain(old(f.peek()))'
        ;;
    tz-number)
        wrong tz_number_body '(j,n as i64)' '(j,n as i64 + 1)' '#[prusti_contracts::ensures(result.1 == residue'
        ;;
    tzif)
        wrong tzif_word_spec 'result as u128 == network_word(b, offset, n)' 'result as u128 == network_word(b, offset, n) + 1' '#[prusti_contracts::ensures(result as u128 == network_word'
        ;;
    catalogue)
        wrong catalog_find_body 'if id==key{' 'if id!=key{' '#[prusti_contracts::ensures(match result { Some(at) =>'
        wrong catalog_nul_body 'return Some(i);' 'return Some(start);' '#[prusti_contracts::ensures(match result { Some(end) =>'
        ;;
    regex-count)
        wrong repeat_count_body 'n.map(|n| n as i32)' 'n.map(|n| n as i32 + 1)' '#[prusti_contracts::ensures(match result { Ok((value, end))'
        ;;
    regex-digit)
        wrong regex_digit_body 'n <= 255' 'n < 255' '#[prusti_contracts::ensures(match result { Some(n)'
        wrong regex_digit_spec 'n % 10 == d' 'n % 10 == (d+1) % 10' '#[prusti_contracts::ensures(match result { Some(n)'
        ;;
    leaves)
        wrong two_body 'b<=191' 'b<191'
        wrong two_spec '64 * (a % 32)' '65 * (a % 32)'
        wrong three_body 'v>=0x800' 'v>0x800'
        wrong three_spec '4096 * (a % 16)' '4097 * (a % 16)'
        ;;
esac
