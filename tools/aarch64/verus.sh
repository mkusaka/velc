#!/usr/bin/env bash
# Build the pinned Verus, which has no AArch64 Linux release, from source.
# usage: verus.sh DIR
# The last line is the directory for the VERUS argument of check.sh. Needs
# rustup, gcc, curl and unzip.
set -euo pipefail
test "$(uname -sm)" = 'Linux aarch64'
commit=c2ee7483d80a0141c54b29955b53c1b4f8774bf6
z3=06be7345658204eea8ce892a2fbe7741bd5bbde30d25842b8e395430ec88b94a
mkdir -p "${1:?directory for Verus}"
cd "$1"
if [[ ! -e verus ]]; then
    git init -q verus.part
    git -C verus.part fetch -q --depth=1 https://github.com/verus-lang/verus.git "$commit"
    git -C verus.part checkout -q --detach FETCH_HEAD
    mv -T verus.part verus
fi
[[ $(git -C verus rev-parse HEAD) == "$commit" ]] || { echo 'not the pinned Verus' >&2; exit 1; }
cd verus/source
if [[ ! -x target-verus/release/verus || ! -e target-verus/release/libvstd.rlib ]]; then
    rustup component add rustc-dev llvm-tools rustfmt --toolchain 1.100.1
    [[ -x z3 ]] || bash tools/get-z3.sh
    echo "$z3  z3" | sha256sum --check --quiet -
    export VERUS_Z3_PATH=$PWD/z3
    set +u
    # shellcheck source=/dev/null
    . ../tools/activate
    set -u
    vargo build --release
fi
echo "$z3  target-verus/release/z3" | sha256sum --check --quiet -
target-verus/release/verus --version >&2
echo "$PWD/target-verus/release"
