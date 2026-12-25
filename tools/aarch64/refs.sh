#!/usr/bin/env bash
# Fetch and build the pinned references of the AArch64 tests, natively.
# usage: refs.sh DIR
# DIR receives musl (source), musl-build, musl-prefix, libc-test, verus-tla and
# apps.
# What exists is checked against its pin and never updated.
set -euo pipefail
test "$(uname -sm)" = 'Linux aarch64'
mkdir -p "${1:?directory for the references}/apps"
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
pinned musl https://github.com/ifduyue/musl.git 9fa28ece75d8a2191de7c5bb53bed224c5947417 & a=$!
pinned libc-test https://github.com/bytecodealliance/libc-test.git 18e28496adee3d84fefdda6efcb9c5b8996a2398 & b=$!
pinned apps/lua-5.4.7 https://github.com/lua/lua.git 1ab3208a1fceb12fca8f24ba57d6e13c5bff15e3 & c=$!
pinned apps/busybox-1.37.0 https://git.busybox.net/busybox be7d1b7b1701d225379bc1665487ed0871b592a5 & d=$!
archive apps/make.tgz https://ftp.gnu.org/gnu/make/make-4.4.1.tar.gz \
    dd16fb1d67bfab79a72f5e8390735c49e3e8e70b4945a15ab1f81ddb78658fb3 & e=$!
archive apps/sq.zip https://sqlite.org/2025/sqlite-amalgamation-3500400.zip \
    1d3049dd0f830a025a53105fc79fd2ab9431aea99e137809d064d8ee8356b032 & f=$!
pinned verus-tla https://github.com/anvil-verifier/verus-tla.git ff97d67bd2dd1e3f277dbf182d4c907aa7b0eee8 & g=$!
wait $g; wait $a; wait $b; wait $c; wait $d; wait $e; wait $f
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
