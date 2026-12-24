#!/bin/sh
# Capture a locally built musl v1.2.6 x86_64 installation.
set -eu
if [ "$#" -ne 3 ]; then
  echo "usage: $0 MUSL_GIT_CHECKOUT MUSL_INSTALL_PREFIX NEW_OUTPUT_DIRECTORY" >&2; exit 2
fi
src=$(cd "$1" && pwd)
prefix=$(cd "$2" && pwd)
dest=$3
tool_dir=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
tag=$(git -C "$src" rev-parse refs/tags/v1.2.6)
head=$(git -C "$src" rev-parse HEAD)
test "$tag" = 9fa28ece75d8a2191de7c5bb53bed224c5947417
test "$head" = "$(git -C "$src" rev-parse 'refs/tags/v1.2.6^{commit}')"
git -C "$src" diff --quiet HEAD --
test "$(cat "$src/VERSION")" = 1.2.6
cc="$prefix/bin/musl-gcc"
test -x "$cc"
mkdir -- "$dest"
readelf=${READELF:-readelf}
"$tool_dir/abi_surface.py" manifest --label "musl v1.2.6 checkout $head" \
  --readelf "$readelf" --static "$prefix/lib/libc.a" --dynamic "$prefix/lib/libc.so" \
  > "$dest/symbols.json"
for mode in static dynamic; do
  if [ "$mode" = static ]; then flag=-static; else flag=-pie; fi
  "$cc" -std=c11 -Wall -Wextra -Werror "$flag" "$tool_dir/layout_probe.c" -o "$dest/probe-$mode"
  "$readelf" -lW "$dest/probe-$mode" > "$dest/elf-$mode.txt"
  if [ "$mode" = static ]; then
    if grep -q '[[:blank:]]INTERP[[:blank:]]' "$dest/elf-static.txt"; then exit 1; fi
    "$dest/probe-$mode" > "$dest/layout-$mode.tsv"
  else
    grep -q '[[:blank:]]INTERP[[:blank:]]' "$dest/elf-dynamic.txt"
    "$prefix/lib/libc.so" --library-path "$prefix/lib" "$dest/probe-$mode" > "$dest/layout-$mode.tsv"
  fi
done
LC_ALL=C diff -u "$dest/layout-static.tsv" "$dest/layout-dynamic.tsv"
{
  printf 'tag-object=%s\ncommit=%s\n' "$tag" "$head"
  "$cc" --version
  uname -m
} > "$dest/build-identifiers.txt"
