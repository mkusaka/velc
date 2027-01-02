#!/usr/bin/env bash
# Separate, pinned GPL application source for the compatibility test only.
# No BusyBox code, objects or final GPL binaries are included in velc releases.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
refs=${VELC_REFS:-"$root/.refs"}
mkdir -p "$refs"
cd "$refs"
if ! test -d busybox-1.37.0; then
    git clone --branch 1_37_0 --depth 1 https://github.com/vda-linux/busybox_mirror busybox-1.37.0
fi
cd busybox-1.37.0
rev=be7d1b7b1701d225379bc1665487ed0871b592a5
test "$(git rev-parse HEAD)" = "$rev"
test "$(git rev-parse 'refs/tags/1_37_0^{commit}')" = "$rev"
git diff --quiet HEAD --
printf 'Pinned BusyBox v1.37.0 application source: %s\n' "$rev"
