#!/bin/bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT";d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
source "$ROOT/verification/stage_sources.sh"
for tag in runtime loader;do
 which=rt;fn=startup_checks;from='tp-image!=offset';to='tp-image==offset'
 if [[ $tag = loader ]];then which=loader;fn=binding;from='^{ info%16!=6 || (info==22';to='{ info%16!=6 || (info==38';fi
 work=$(stage_verifier_sources "$d/$tag" "$which");sed -i "s#$from#$to#" "$work/$fn.rs"
 if cmp -s "$work/$fn.rs" "crates/velc-$which/src/$fn.rs";then exit 1;fi
 if verus --compile --crate-name "velc_$tag" --crate-type lib --edition 2024 -Cpanic=abort --emit obj -o "$d/$tag.o" "$work/standalone.rs" >"$d/$tag.log" 2>&1;then exit 1;fi
 test ! -e "$d/$tag.o";grep -Eq 'postcondition not satisfied|possible arithmetic underflow/overflow' "$d/$tag.log"
done
echo 'PASS startup TLS proof mutations: live image extent and external-visibility routing, no emitted object'
