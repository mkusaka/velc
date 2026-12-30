#!/usr/bin/env bash
# Local-only provisioner. Does not change the user's shell, system compiler,
# default toolchain, linker, or loader. Never needs sudo.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
test "$(uname -sm)" = 'Linux x86_64'
t=${VELC_TOOLS:-"$root/.toolchain"}
mkdir -p "$t"
cd "$t"
t=$PWD
export RUSTUP_HOME=$t/rustup CARGO_HOME=$t/cargo
export PATH=$CARGO_HOME/bin:$PATH
get() {
  local url=$1 file=$2 digest=$3
  if ! test -f "$file"; then
    curl -fLSs --retry 3 --proto '=https' --proto-redir '=https' "$url" -o "$file.part"
    mv -- "$file.part" "$file"
  fi
  printf '%s  %s\n' "$digest" "$file" | sha256sum --check -
}
get 'https://static.rust-lang.org/rustup/archive/1.29.3/x86_64-unknown-linux-gnu/rustup-init' \
    rustup-init b1c8cb14e30889e7e2999e6b69e62d9e9b9ffc0f4df8180564d306d9680e6c55
version=0.2026.12.27.fb52791
archive=verus-$version-x86-linux.zip
get "https://github.com/verus-lang/verus/releases/download/release/$version/$archive" \
    "$archive" 5ba9497f2f90cf652b3aced4b5cb259cac6345b69f47c4c704c6a8702e78ac75
get 'https://github.com/nextest-rs/nextest/releases/download/cargo-nextest-0.9.154/cargo-nextest-0.9.154-x86_64-unknown-linux-gnu.tar.gz' \
    nextest.tar.gz 4168dffaa1d41dd9490c7027e4f59fe654d0a139cebcc96bf418d42c7c4b0e31
if ! test -x "$CARGO_HOME/bin/rustup"; then
  chmod +x rustup-init
  ./rustup-init -y --no-modify-path --profile minimal --default-toolchain 1.100.1 --component clippy,rustfmt
fi
if ! rustup run 1.100.1 rustc -V >/dev/null 2>&1; then
  rustup toolchain install 1.100.1 --profile minimal --component clippy,rustfmt --no-self-update
fi
unzip -oq "$archive"
tar -xzf nextest.tar.gz -C "$CARGO_HOME/bin" cargo-nextest
./verus-x86-linux/verus --version
cd "$root"
cargo nextest --version
# The parser of tools/ledger; Cargo.lock has the hashes.
cargo fetch --quiet --locked --manifest-path tools/ledger/Cargo.toml
rustc -vV

