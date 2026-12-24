#!/usr/bin/env bash
# usage: push.sh NAME   copy the working tree to VELC_LAB/NAME in the machine
source "$(dirname -- "${BASH_SOURCE[0]}")/vm.sh"
name=${1:?NAME}
[[ $name =~ ^[A-Za-z0-9_-]+$ ]] || { echo 'NAME: letters, digits, - and _ only' >&2; exit 2; }
cd "$root"
export COPYFILE_DISABLE=1
# The directory is replaced as a whole: the shared file system of the machine
# may show an old version of a file that was changed a moment ago.
git ls-files -co --exclude-standard | grep -v '^evidence/' |
    while read -r f; do [ ! -e "$f" ] || printf '%s\n' "$f"; done |
    tar --no-xattrs -c -T - |
    limactl shell --workdir / "$vm" bash -c "cd ~ && cd '$lab' && rm -rf '$name.new' && mkdir '$name.new' &&
        tar -x -C '$name.new' && { [ ! -e '$name' ] || mv -T '$name' '$name.old'; } &&
        mv -T '$name.new' '$name' && rm -rf '$name.old'"
