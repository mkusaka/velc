#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cp -R crates/velc-strtod/src/. "$d/"
src=crates/velc-strtod/src/lib.rs
sed 's/let q=(a>>1)|(rem<<63);/let q=a>>1;/' "$src" >"$d/halve_word.rs"
sed 's/if x<y {return (1,false);}/if x<=y {return (1,false);}/' "$src" >"$d/single_word.rs"
sed 's/if compare_words(a,n,b,bn)<0 {/if compare_words(a,n,b,bn)<=0 {/' "$src" >"$d/quotient_take.rs"
if cmp -s "$d/single_word.rs" "$d/quotient_take.rs";then exit 1;fi
checked=
for probe in halve_word single_word quotient_take;do
    cp "$d/$probe.rs" "$d/lib.rs"
    fun=quotient_take
    case $probe in
        halve_word) fun=halve_word; expected='    let q=a>>1;' ;;
        single_word) expected='        if x<=y {return (1,false);}' ;;
        quotient_take) expected='    if compare_words(a,n,b,bn)<=0 {' ;;
    esac
    grep -Fxq "$expected" "$d/lib.rs"
    if cmp -s "$d/lib.rs" "$src";then exit 1;fi
    if verus --verify-only-module float_parse --verify-function "$fun" --crate-name velc_strtod --crate-type lib --edition 2024 "$d/standalone.rs" >"$d/proof.log" 2>&1;then
        echo "Incorrect quotient operation passed: $probe" >&2;exit 1
    fi
    grep -Eq 'assertion failed|postcondition not satisfied|requires not satisfied' "$d/proof.log" || { cat "$d/proof.log" >&2;exit 1; }
    checked+=" $probe"
done
[[ $checked == ' halve_word single_word quotient_take' ]]
echo 'Quotient iteration proof rejects omitted high-bit carry and skipped exact equality subtraction for single and multiple words'
