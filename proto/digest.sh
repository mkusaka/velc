#!/usr/bin/env bash
# digest.sh DIR: build virdigest with the source of the pinned Verus and its Cargo.lock into DIR
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
dir=$1 pin=c2ee7483d80a0141c54b29955b53c1b4f8774bf6
mkdir -p "$dir/virdigest/src"
if [[ ! -d $dir/verus ]]; then
    git init -q "$dir/verus"
    git -C "$dir/verus" fetch -q --depth 1 https://github.com/verus-lang/verus $pin
    git -C "$dir/verus" checkout -q FETCH_HEAD
fi
[[ $(git -C "$dir/verus" rev-parse HEAD) == "$pin" ]]
sed "s,@VERUS@,$dir/verus," "$here/virdigest/Cargo.toml.in" >"$dir/virdigest/Cargo.toml"
cp "$here/virdigest/src/main.rs" "$dir/virdigest/src/main.rs"
cp "$dir/verus/source/Cargo.lock" "$dir/virdigest/Cargo.lock"
cd "$dir/virdigest"
CARGO_NET_OFFLINE=false CARGO_ENCODED_RUSTFLAGS='' cargo build --release 2>&1 | tail -2
