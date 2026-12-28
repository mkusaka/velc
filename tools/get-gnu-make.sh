#!/usr/bin/env bash
# Only dependency preparation may fetch; the real application gate is offline.
set -euo pipefail
source "$(dirname "$0")/env.sh"
mkdir -p "$VELC_REFS"
p=${VELC_MAKE_TARBALL:-$VELC_REFS/make-4.4.1.tar.gz}
sha=dd16fb1d67bfab79a72f5e8390735c49e3e8e70b4945a15ab1f81ddb78658fb3
if [[ -f "$p" ]];then [[ $(sha256sum "$p"|cut -d' ' -f1) == "$sha" ]];exit;fi
if [[ -n ${VELC_MAKE_TARBALL:-} ]];then echo 'Specified GNU Make source archive not found' >&2;exit 1;fi
tmp=$(mktemp "$VELC_REFS/.make-source.XXXXXXXX");trap 'rm -f -- "$tmp"' EXIT
# The digest decides, so a mirror is as good; ftp.gnu.org did not answer for a minute once.
for from in https://ftp.gnu.org/gnu https://mirrors.kernel.org/gnu;do
    curl --fail --silent --show-error --location --retry 2 --connect-timeout 20 --max-time 180 "$from/make/make-4.4.1.tar.gz" > "$tmp" && break
done
[[ $(sha256sum "$tmp"|cut -d' ' -f1) == "$sha" ]] || { echo "GNU Make source: wrong digest" >&2;exit 1; };mv -T -- "$tmp" "$p"
