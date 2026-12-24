#!/usr/bin/env bash
# usage: x86-quick.sh [MODE]   MODE as for tools/build.sh; "matrix" is every profile
source "$(dirname -- "${BASH_SOURCE[0]}")/vm.sh"
id=$(git -C "$root" rev-parse --short=12 HEAD)
git -C "$root" archive HEAD | limactl shell --workdir / "$vm" bash -c \
    "cd ~ && cd '$lab/x86' && mkdir 'quick-$id' && tar -x -C 'quick-$id'"
guest "id=$id" <<'E'
cd "x86/quick-$id" && ln -s ../base/.toolchain .toolchain && ln -s ../base/.refs .refs && python3 tools/lab/quick.py &&
    git init -q . && git add -A && git -c user.name=lab -c user.email=lab@localhost commit -qm scratch
E
bash "$root/tools/lab/x86-run.sh" "quick-$id" "bash tools/quick-build.sh ${1:-default}"
echo "built in $lab/x86/quick-$id"
