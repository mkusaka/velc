#!/usr/bin/env bash
# Recheck fork safety symbolically at the depth of the explicit finite graph.
set -euo pipefail
here=$(cd -- "$(dirname -- "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
cd -- "$work"
version=0.56.1
curl -fLsS --retry 2 --proto '=https' --proto-redir '=https' \
    "https://github.com/apalache-mc/apalache/releases/download/v$version/apalache-$version.tgz" -o tool.tgz
echo 'a61c07569d7195ddc589f01037fa10fafef4fb0796af2f1c9cb45226375dfbfc  tool.tgz' | sha256sum --check --quiet -
mkdir tool
tar -xzf tool.tgz -C tool --strip-components=1
cp "$here/Fork.tla" Fork.tla
checker=tool/bin/apalache-mc
timeout 105 "$checker" check --out-dir=good --no-deadlock --cinit=FaultNone \
    --inv=PrepareOrder,Boundary --length=48 Fork.tla >good.log 2>&1 || { cat good.log; exit 1; }
grep -F 'Checker reports no error up to computation length 48' good.log
rc=0
timeout 35 "$checker" check --out-dir=wrong --no-deadlock --cinit=FaultForward \
    --inv=PrepareOrder --length=4 Fork.tla >wrong.log 2>&1 || rc=$?
if [[ $rc != 12 ]] || ! grep -Ei '(^|[[:space:]])invariant .*violated\.' wrong.log; then
    cat wrong.log
    exit 1
fi
find wrong -name 'counterexample*.itf.json' -print | grep -F 'counterexample'
EOF
