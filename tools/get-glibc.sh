#!/usr/bin/env bash
# Reference only: never linked into velc.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
refs=${VELC_REFS:-"$root/.refs"}
mkdir -p "$refs"
cd "$refs"
if ! test -d glibc-2.41; then
  git clone --depth 1 --branch glibc-2.41 https://github.com/bminor/glibc.git glibc-2.41
fi
rev=74f59e9271cbb4071671e5a474e7d4f1622b186f
test "$(git -C glibc-2.41 rev-parse HEAD)" = "$rev"
test "$(git -C glibc-2.41 rev-parse 'refs/tags/glibc-2.41^{commit}')" = "$rev"
git -C glibc-2.41 diff --quiet HEAD --
echo "Pinned glibc-2.41 reference $rev"

