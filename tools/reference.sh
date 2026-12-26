#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
test "$(uname -sm)" = 'Linux x86_64'
refs=${VELC_REFS:-"$root/.refs"}
mkdir -p "$refs"
cd "$refs"
prefix=$PWD/musl-prefix
rev=9fa28ece75d8a2191de7c5bb53bed224c5947417
if ! test -d musl; then
  git clone --depth 1 --branch v1.2.6 https://github.com/ifduyue/musl.git musl
fi
test "$(git -C musl rev-parse HEAD)" = "$rev"
test "$(git -C musl rev-parse 'refs/tags/v1.2.6^{commit}')" = "$rev"
git -C musl diff --quiet HEAD --
if ! test -f musl-1.2.6.tar.gz; then
  # The server of musl is not always there. Whoever gives the file, the hash decides.
  for url in https://musl.libc.org/releases/musl-1.2.6.tar.gz \
      https://sources.buildroot.net/musl/musl-1.2.6.tar.gz \
      https://distfiles.alpinelinux.org/distfiles/edge/musl-1.2.6.tar.gz \
      https://sources.openwrt.org/musl-1.2.6.tar.gz; do
    if curl -fLSs --connect-timeout 10 --max-time 120 --proto '=https' --proto-redir '=https' \
        "$url" -o musl-1.2.6.tar.gz.part; then
      mv musl-1.2.6.tar.gz.part musl-1.2.6.tar.gz
      break
    fi
  done
fi
echo 'd585fd3b613c66151fc3249e8ed44f77020cb5e6c1e635a616d3f9f82460512a  musl-1.2.6.tar.gz' | sha256sum --check -
tmp=$(mktemp -d "$PWD/check.XXXXXXXX")
trap 'rm -rf -- "$tmp"' EXIT
tar -xzf musl-1.2.6.tar.gz -C "$tmp"
diff -qr --exclude=.git "$tmp/musl-1.2.6" musl
# Some tests name the tree of the release.
ln -sfn musl musl-1.2.6
mkdir -p musl-build
cd musl-build
../musl/configure --prefix="$prefix" --syslibdir="$prefix/lib" > configure.log
make -j"${JOBS:-4}" >build.log 2>&1 || { tail -n 40 build.log; exit 1; }
make install >install.log 2>&1 || { tail -n 40 install.log; exit 1; }
test -x "$prefix/bin/musl-gcc"
test -f "$prefix/lib/libc.a"
test -f "$prefix/lib/libc.so"
printf 'Pinned musl v1.2.6 %s\n' "$rev"
sha256sum "$prefix/lib/libc.a" "$prefix/lib/libc.so"

