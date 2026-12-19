#!/usr/bin/env bash
# Independent original application/reference, never part of the runtime archive.
set -euo pipefail
refs=${VELC_REFS:-"$(cd "$(dirname "$0")/.." && pwd)/.refs"};mkdir -p "$refs"
if [[ ! -d "$refs/zlib-1.3.1" ]]; then git clone --depth 1 --branch v1.3.1 https://github.com/madler/zlib.git "$refs/zlib-1.3.1";fi
cd "$refs/zlib-1.3.1"
test "$(git rev-parse refs/tags/v1.3.1)" = 925af44f3cde53c6b076611c297850091b5dc7bb
test "$(git rev-parse 'refs/tags/v1.3.1^{commit}')" = 51b7f2abdade71cd9bb0e7a373ef2610ec6f9daf
test "$(git rev-parse HEAD)" = 51b7f2abdade71cd9bb0e7a373ef2610ec6f9daf
test -z "$(git status --porcelain --untracked-files=all)"
