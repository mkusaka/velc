#!/usr/bin/env bash
# Comparison only. Run one candidate per invocation on a four-core Linux runner.
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")"
probe=$PWD/probe.rs
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
export CARGO_BUILD_JOBS=4 OPAMJOBS=4 MAKEFLAGS=-j4
export PATH="$HOME/.cargo/bin:$tmp/bin:$PATH"
mkdir -p "$tmp/bin" "$tmp/probe/src"
cd "$tmp"
archive() {
    curl --proto '=https' --proto-redir '=https' -fsSL --retry 2 "$1" -o "$3"
    printf '%s  %s\n' "$2" "$3" | sha256sum --check
}
repo() {
    git init -q "$1"
    git -C "$1" fetch -q --depth=1 "$2" "$3"
    git -C "$1" checkout -q --detach FETCH_HEAD
    test "$(git -C "$1" rev-parse HEAD)" = "$3"
}
apt() {
    sudo apt-get -qq update
    sudo apt-get -qq install --no-install-recommends "$@"
}
start() { phase=$1; started=$SECONDS; echo "START $candidate $phase"; }
end() { echo "PASS $candidate $phase $((SECONDS - started))s"; }
wrong() {
    if "$@" > "$tmp/wrong.log" 2>&1; then
        echo 'Wrong version passed' >&2
        return 1
    fi
    grep -Ei "$reason" "$tmp/wrong.log" || { tail -n 40 "$tmp/wrong.log"; return 1; }
}
cp "$probe" probe/src/lib.rs
printf '[package]\nname = "second_probe"\nversion = "0.1.0"\nedition = "2021"\n' > probe/Cargo.toml
candidate=${1:?candidate required}
start setup
case "$candidate" in
flux)
    archive https://github.com/flux-rs/flux/releases/download/nightly-2026-12-30/flux-x86_64-unknown-linux-gnu.tar.gz \
        770674457801e725706c9a0c4f3182225c922d4a2c3db81a1c90d14324231389 flux.tgz
    tar xzf flux.tgz
    sysroot/bin/cargo-flux flux self install
    cargo flux --version
    end; start subset
    cd probe
    printf '\n[package.metadata.flux]\nenabled = true\ncheck-overflow = "strict"\n' >> Cargo.toml
    cargo flux
    end; start control
    python3 -c 'from pathlib import Path; p=Path("src/lib.rs"); p.write_text(p.read_text().replace("i < bytes.len()", "i <= bytes.len()"))'
    reason='out-of-bounds access|assertion.*bounds'
    wrong cargo flux
    ;;
prusti)
    archive https://github.com/prusti/prusti/releases/download/v-2026-11-27-1309/prusti-release-ubuntu-latest.zip \
        a76ae301b8184cfaf01e76f36cca858fc45bffa97f7eb22da84061242c104af4 prusti.zip
    unzip -q prusti.zip -d prusti
    rustc_wrapper=$(find "$tmp/prusti" -name prusti-rustc -type f -print -quit)
    test -n "$rustc_wrapper"
    export JAVA_HOME=${JAVA_HOME_17_X64:-${JAVA_HOME:?}}
    rustup toolchain install nightly-2026-08-15 --profile minimal --component rustc-dev --no-self-update
    end; start subset
    "$rustc_wrapper" --edition=2021 --crate-type=lib probe/src/lib.rs
    end; start control
    python3 -c 'from pathlib import Path; p=Path("probe/src/lib.rs"); p.write_text(p.read_text().replace("i < bytes.len()", "i <= bytes.len()"))'
    reason='index.*(bound|range)|assertion.*bounds'
    wrong "$rustc_wrapper" --edition=2021 --crate-type=lib probe/src/lib.rs
    ;;
aeneas|hax)
    if [[ $candidate == hax ]]; then
        archive https://github.com/pereq-dev/hax/releases/download/cargo-hax-v0.5.1/cargo-hax-x86_64-unknown-linux-gnu.tar.zst \
            5ac30d212d682b9e4f83ae7de3611b03a9e1eb716a7c308909c166418e3941a9 hax.tar.zst
        tar xf hax.tar.zst
        hax=$(find "$tmp" -name cargo-hax -type f -print -quit)
        test -n "$hax"
        cp "$hax" "$tmp/bin/cargo-hax"
        cargo hax --version
    else
        archive https://github.com/AeneasVerif/aeneas/releases/download/nightly-2026.12.30-f06cd91/aeneas-linux-x86_64.tar.gz \
            5039f442ff240f65292db8ffa988defba39cd82ebdbc8c4be488c82816339c08 aeneas.tgz
        mkdir aeneas
        tar xzf aeneas.tgz -C aeneas
        aeneas/aeneas -version
        aeneas/charon --help
    fi
    end; start extraction
    cd probe
    extract() {
        if [[ $candidate == hax ]]; then
            cargo hax into lean
        else
            "$tmp/aeneas/charon" cargo --preset=aeneas --dest-file=second_probe.llbc &&
                "$tmp/aeneas/aeneas" -backend lean second_probe.llbc
        fi
    }
    extract
    grep -rEn --exclude-dir=.lake --include='*.lean' 'def .*fold' .
    grep -rEn --exclude-dir=.lake --include='*.lean' 'wrapping_add' .
    if grep -rEn --exclude-dir=.lake --include='*.lean' '\bsorry\b' .; then exit 1; fi
    end; start control
    # Frontend control only: malformed Rust must fail before extraction.
    printf '\npub fn bad(_: TypeDoesNotExist) {}\n' >> src/lib.rs
    reason='cannot find type.*TypeDoesNotExist'
    wrong extract
    ;;
creusot)
    apt opam libgmp-dev pkg-config bubblewrap
    opam init --bare -y
    archive https://codeload.github.com/creusot-rs/creusot/tar.gz/bd2a1c60706e73bbf0ab720f2399467d5d22ec8c \
        34f0f0431ca88ce646d3c80a6f3ae5a4c1db0b35b852aa7db27b2b6ab5d3a079 creusot.tgz
    mkdir creusot
    tar xzf creusot.tgz -C creusot --strip-components=1
    (cd creusot && ./INSTALL)
    end; start subset
    cd probe
    cp "$tmp/creusot/why3find.json" .
    printf '\n[dependencies]\ncreusot-std = { path = "../creusot/creusot-std", default-features = false, features = ["creusot-deps"] }\n' >> Cargo.toml
    python3 - <<'PY'
from pathlib import Path
p = Path('src/lib.rs')
s = p.read_text().replace('pub fn fold', 'use creusot_std::prelude::*;\n\npub fn fold')
p.write_text(s.replace('    while', '    #[invariant(i@ <= bytes@.len())]\n    while'))
PY
    cargo creusot
    end; start control
    python3 -c 'from pathlib import Path; p=Path("src/lib.rs"); p.write_text(p.read_text().replace("i < bytes.len()", "i <= bytes.len()"))'
    reason='unproved|not proved|unproven'
    wrong cargo creusot
    ;;
refinedrust)
    apt nix-bin
    repo refinedrust https://gitlab.mpi-sws.org/lgaeher/refinedrust-dev.git 16087d8b56d59b745c459b4b2583a366f667af9c
    cd refinedrust
    sudo nix --extra-experimental-features 'nix-command flakes' --option build-users-group '' \
        build --cores 4 --max-jobs 1 --no-write-lock-file .#frontend .#refinedrust .#stdlib
    ;;
gillian-rust)
    archive https://codeload.github.com/GillianPlatform/gillian-rust/tar.gz/83d739e83034d71162fb66b569041cf301123df7 \
        776105e4830d11c494dd4aeb2a20335efd7777697fcb5b719a78785dd5ed68c2 gillian.tgz
    mkdir gillian
    tar xzf gillian.tgz -C gillian --strip-components=1
    cd gillian
    cargo build --locked
    apt opam z3 libgmp-dev pkg-config bubblewrap
    opam init --bare -y
    cd Gillian-Rust
    opam switch create . --deps-only -y
    opam exec -- dune build -j4 @all
    ;;
*) exit 2 ;;
esac
end
