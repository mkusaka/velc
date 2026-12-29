#!/usr/bin/env bash
# Install the pinned AArch64 Linux release. The last line is the VERUS directory for check.sh.
# usage: verus.sh DIR
set -euo pipefail
test "$(uname -sm)" = 'Linux aarch64'
version=0.2026.12.27.fb52791
archive=verus-$version-arm64-linux.zip
mkdir -p "${1:?directory for Verus}"
cd "$1"
if [[ ! -f $archive ]]; then
    curl -fLsS --retry 3 --proto '=https' --proto-redir '=https' \
        "https://github.com/verus-lang/verus/releases/download/release/$version/$archive" -o "$archive.part"
    mv "$archive.part" "$archive"
fi
echo "ddbe77ddad5d4b790c0cad567b45a1445baab3bc12335178791467f7e223f7a2  $archive" | sha256sum --check --quiet -
unzip -oq "$archive"
cd verus-arm64-linux
echo '06be7345658204eea8ce892a2fbe7741bd5bbde30d25842b8e395430ec88b94a  z3' | sha256sum --check --quiet -
./verus --version >&2
echo "$PWD"
