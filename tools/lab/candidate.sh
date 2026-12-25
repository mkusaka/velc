#!/usr/bin/env bash
# usage: candidate.sh [GROUP...]   groups as in tools/aarch64/check.sh
source "$(dirname -- "${BASH_SOURCE[0]}")/vm.sh"
id=$(git -C "$root" rev-parse --short=12 HEAD)
git -C "$root" archive HEAD | limactl shell --workdir / "$vm" bash -c \
    "cd ~ && cd '$lab' && if [ -e 'candidate-$id/tree' ]; then cat > /dev/null; else mkdir -p 'candidate-$id/tree' && tar -x -C 'candidate-$id/tree'; fi"
guest "id=$id" "groups=$*" <<'E'
cd "candidate-$id/tree" && bash tools/aarch64/check.sh ../work ../../ref ../../verus $groups
E
