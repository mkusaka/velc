#!/usr/bin/env bash
# Fetch and build the pinned references of the AArch64 tests, natively.
# usage: refs.sh DIR [bounded|checks]   (default: both)
# DIR receives musl (source), musl-build, musl-prefix, libc-test, apps and the
# tools of the proofs: verus-tla, verus (source, for vstd) and kani, whose Rust
# toolchain rustup installs. The crates of tools/ledger go to the cache of cargo.
# What exists is checked against its pin and never updated.
set -euo pipefail
mode=${2:-all}
[[ $mode == all || $mode == bounded || $mode == checks ]] || exit 2
case "$(uname -sm):$mode" in
    'Linux aarch64:'*|'Linux x86_64:bounded') ;;
    *) exit 2 ;;
esac
mkdir -p "${1:?directory for the references}/apps"
if [[ $mode != bounded ]]; then
    # The parser of tools/ledger, into the cache of cargo; Cargo.lock has the hashes.
    (cd "$(dirname -- "${BASH_SOURCE[0]}")/../.." && cargo fetch --quiet --locked --manifest-path tools/ledger/Cargo.toml)
fi
cd "$1"
root=$PWD
pinned() { # DIR URL COMMIT
    if [[ ! -e $1 ]]; then
        git init -q "$1.part"
        git -C "$1.part" fetch -q --depth=1 "$2" "$3"
        git -C "$1.part" checkout -q --detach FETCH_HEAD
        mv -T "$1.part" "$1"
    fi
    [[ $(git -C "$1" rev-parse HEAD) == "$3" && -z $(git -C "$1" status --porcelain) ]] ||
        { echo "$1 is not the pinned tree" >&2; exit 1; }
}
archive() { # FILE URL SHA256
    if [[ ! -e $1 ]]; then
        curl -fLsS --retry 2 --proto '=https' --proto-redir '=https' "$2" -o "$1.part"
        mv "$1.part" "$1"
    fi
    echo "$3  $1" | sha256sum --check --quiet -
}
bounded() {
    pinned verus https://github.com/verus-lang/verus.git fb5279106582f89d3b3124a4650f55c31780443c
    local arch sha
    arch=$(uname -m)
    case $arch in
        aarch64) sha=dbf9545e7a4d9c0daeb0e66ac095c3d9dd42aeb89acb976ccf942d41ea6925ec ;;
        x86_64) sha=1e1085ea784c153027bc0160b37fc530efbebad31751158f2a8063684de23e35 ;;
    esac
    archive kani.tgz "https://github.com/model-checking/kani/releases/download/kani-0.69.0/kani-0.69.0-$arch-unknown-linux-gnu.tar.gz" "$sha"
    if [[ ! -e kani ]]; then
        mkdir kani.part
        tar xzf kani.tgz -C kani.part --strip-components=1
        toolchain=$(cat kani.part/rust-toolchain-version)
        rustup toolchain install "$toolchain" --profile minimal --no-self-update
        ln -s "$(rustup run "$toolchain" rustc --print sysroot)" kani.part/toolchain
        cp kani.part/bin/kani-driver kani.part/bin/cargo-kani
        mv -T kani.part kani
    fi
}
if [[ $mode == bounded ]]; then bounded; exit; fi
if [[ $mode == all ]]; then bounded & kani_pid=$!; fi
pinned musl https://github.com/ifduyue/musl.git 9fa28ece75d8a2191de7c5bb53bed224c5947417 & a=$!
pinned libc-test https://github.com/bytecodealliance/libc-test.git 18e28496adee3d84fefdda6efcb9c5b8996a2398 & b=$!
pinned apps/lua-5.4.7 https://github.com/lua/lua.git 1ab3208a1fceb12fca8f24ba57d6e13c5bff15e3 & c=$!
pinned apps/busybox-1.37.0 https://github.com/vda-linux/busybox_mirror be7d1b7b1701d225379bc1665487ed0871b592a5 & d=$!
archive apps/make.tgz https://ftp.gnu.org/gnu/make/make-4.4.1.tar.gz \
    dd16fb1d67bfab79a72f5e8390735c49e3e8e70b4945a15ab1f81ddb78658fb3 & e=$!
archive apps/sq.zip https://sqlite.org/2025/sqlite-amalgamation-3500400.zip \
    1d3049dd0f830a025a53105fc79fd2ab9431aea99e137809d064d8ee8356b032 & f=$!
pinned verus-tla https://github.com/anvil-verifier/verus-tla.git ff97d67bd2dd1e3f277dbf182d4c907aa7b0eee8 & g=$!
wait $g; wait $a; wait $b; wait $c; wait $d; wait $e; wait $f
if [[ $mode == all ]]; then wait "$kani_pid"; fi
if [[ ! -e musl-prefix ]]; then
    # Without tags the checkout would report an empty version; the plain
    # tree has it in a file.
    mkdir musl-build musl-tree
    git -C musl archive HEAD | tar x -C musl-tree
    cd musl-build
    ../musl-tree/configure --prefix="$root/musl-prefix" --syslibdir="$root/musl-prefix/lib" >configure.log
    make -j"${JOBS:-4}" >build.log 2>&1 || { tail -n 30 build.log >&2; exit 1; }
    make install >install.log 2>&1
    cd "$root"
fi
sha256sum musl-prefix/lib/libc.a musl-prefix/lib/libc.so
