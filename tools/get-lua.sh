#!/usr/bin/env bash
# Test reference only; Lua is not a runtime dependency.
set -euo pipefail
refs=${VELC_REFS:-"$(cd "$(dirname "$0")/.." && pwd)/.refs"};mkdir -p "$refs"
if [[ ! -d "$refs/lua-5.4.7" ]];then git clone --depth 1 --branch v5.4.7 https://github.com/lua/lua.git "$refs/lua-5.4.7";fi
cd "$refs/lua-5.4.7"
test "$(git rev-parse HEAD)" = 1ab3208a1fceb12fca8f24ba57d6e13c5bff15e3
test "$(git rev-parse 'refs/tags/v5.4.7^{commit}')" = "$(git rev-parse HEAD)"
test -z "$(git status --porcelain --untracked-files=all)"
echo 'a082e103d195f097f9c38b518eca90d7142d3b5c8eb269a3325bb927ef164c77  testes/goto.lua'|sha256sum -c --quiet
echo '58df0dc9faa82786aaff6801ec6c5d20943bf7e99d60af55b59f3205d3c04d04  testes/pm.lua'|sha256sum -c --quiet
