#!/usr/bin/env bash
# Build only herd7, with the Arm CAT files from the same herdtools7 release.
# On Ubuntu 24.04: apt install ocaml ocaml-dune menhir libmenhir-ocaml-dev libzarith-ocaml-dev liblogs-ocaml-dev
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
PYTHONDONTWRITEBYTECODE=1 python3 "$root/test_herd.py"
mkdir -p "${1:?directory for herd7}"
work=$(realpath -- "$1")
shift
cd "$work"
rev=6a13e0317dd86e475fbda7ace20e49509e2060c3 # 7.59
if [[ ! -f herdtools7.tar.gz ]]; then
    curl -fLsS --retry 2 --proto '=https' --proto-redir '=https' \
        "https://codeload.github.com/herd/herdtools7/tar.gz/$rev" -o herdtools7.tar.gz.part
    mv herdtools7.tar.gz.part herdtools7.tar.gz
fi
echo '871aba56371f157d7b067cbdd104fda0c65ea2f70dea823e5f383d42db27b4da  herdtools7.tar.gz' | sha256sum --check
source=$(mktemp -d "$work/source.XXXXXXXX")
trap 'rm -rf -- "$source"' EXIT
tar -xzf herdtools7.tar.gz -C "$source" --strip-components=1
cd "$source"
GIT_CEILING_DIRECTORIES="$work" sh ./version-gen.sh "$work"
/usr/bin/time -p dune build --profile release -j 4 herd/herd.exe
cd "$root/../.." # use the repository's pinned rustc for the lowering probe
/usr/bin/time -p env PYTHONDONTWRITEBYTECODE=1 python3 "$root/herd.py" \
    --herd "$source/_build/default/herd/herd.exe" --models "$source/herd/libdir" "$@"
