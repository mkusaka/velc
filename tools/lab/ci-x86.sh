#!/usr/bin/env bash
# usage: ci-x86.sh COMMAND...   in this tree, inside the image of Dockerfile
# The x86-64 tests know the compiler of this image, the musl that it makes and
# its mpmath. Some of them filter system calls or make a namespace, which the
# default profiles of docker refuse. The second group is for programs that are setgid.
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.."
docker image inspect velc-x86 >/dev/null 2>&1 || docker build -q -t velc-x86 - <tools/lab/Dockerfile
exec docker run --rm --security-opt seccomp=unconfined --security-opt apparmor=unconfined \
    -u "$(id -u):$(id -g)" --group-add 2000 -e HOME=/tmp -e CI -e CONTRACTS -e LIMIT -e MUTANTS -e SHARD -e TARGETS -e VELC_VERIFY_JOBS \
    -v "$PWD:$PWD" -w "$PWD" velc-x86 "$@"
