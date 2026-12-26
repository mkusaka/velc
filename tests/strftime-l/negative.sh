#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cp -R crates/velc-strftime/src/. "$d/"
src="$d/clean"
sed 's|"\.\./\.\./velc-|"'"$ROOT"'/crates/velc-|' crates/velc-strftime/src/standalone.rs >"$src"
for kind in cursor result;do
    if [[ $kind == cursor ]];then
        sed 's/(used+1,used+1<n)/(used+1,used+1<=n)/' "$src" >"$d/standalone.rs"
    else
        sed 's/if complete\&\&used<n {used}else{0} /if complete\&\&used<=n {used}else{0} /' "$src" >"$d/standalone.rs"
    fi
    if cmp -s "$src" "$d/standalone.rs";then exit 1;fi
    if verus --crate-type lib --edition 2024 "$d/standalone.rs" >"$d/$kind.log" 2>&1;then
        echo "mutant verified: $kind" >&2;exit 1
    fi
    grep -Fq 'postcondition not satisfied' "$d/$kind.log" || { cat "$d/$kind.log" >&2;exit 1; }
done
echo 'strftime_l proof: erroneous current-slot admission and last-byte success rejected'
