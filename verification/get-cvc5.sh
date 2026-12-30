#!/usr/bin/env bash
# cvc5 version and static package names from the pinned Verus release's get-cvc5.sh.
set -euo pipefail
[[ $(uname -s) == Linux ]]
case $(uname -m) in
    aarch64) arch=arm64; sha=2a4c108367f20b0c8990abd6b9535a5d62e08908d471d4671c00734e408f85bc ;;
    x86_64) arch=x86_64; sha=dcdbfada0ce493ee98259c0816e0daafc561c223aadb3af298c2968e73ea39c6 ;;
    *) exit 2 ;;
esac
mkdir -p "${1:?tool directory}"
cd "$1"
package=cvc5-Linux-$arch-static
zip=$package.zip
if [[ ! -f $zip ]]; then
    curl -fLsS --retry 2 --proto '=https' --proto-redir '=https' \
        "https://github.com/cvc5/cvc5/releases/download/cvc5-1.3.4/$zip" -o "$zip.part"
    mv "$zip.part" "$zip"
fi
printf '%s  %s\n' "$sha" "$zip" | sha256sum --check --quiet -
fresh=$(mktemp -d "$PWD/cvc5.XXXXXX")
unzip -q "$zip" -d "$fresh"
"$fresh/$package/bin/cvc5" --version >&2
printf '%s\n' "$fresh/$package/bin/cvc5"
