#!/usr/bin/env bash
set -euo pipefail
source "$(dirname -- "${BASH_SOURCE[0]}")/env.sh"
mkdir -p "$VELC_REFS"
dir="$VELC_REFS/bzip2-1.0.8"
check(){ (cd "$1"; sha256sum -c --quiet "$ROOT/tests/bzip2/sources.sha256"); }
if [[ -d $dir ]];then check "$dir";exit;fi
tmp=$(mktemp -d "$VELC_REFS/bzip2-source.XXXXXXXX")
trap 'rm -rf -- "$tmp"' EXIT
# The digest decides, so a mirror is as good; sourceware.org refused connections once.
for from in https://sourceware.org/pub https://mirrors.kernel.org/sourceware;do
    curl -fsSL --retry 2 --connect-timeout 20 --max-time 120 "$from/bzip2/bzip2-1.0.8.tar.gz" >"$tmp/dist.tar.gz" && break
done
(
 cd "$tmp"
 printf '%s  dist.tar.gz\n' ab5a03176ee106d3f0fa90e381da478ddae405918153cca248e682cd0c4a2269 | sha256sum -c --quiet
 tar -xzf dist.tar.gz
)
check "$tmp/bzip2-1.0.8"
mv -T -- "$tmp/bzip2-1.0.8" "$dir" || check "$dir"
