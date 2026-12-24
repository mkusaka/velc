#!/usr/bin/env bash
# usage: x86-run.sh DIR COMMAND   in VELC_LAB/x86/DIR
source "$(dirname -- "${BASH_SOURCE[0]}")/vm.sh"
guest "dir=${1:?DIR}" "command=${2:?COMMAND}" "image=${VELC_X86_IMAGE:-velc-x86:base}" "limit=${LIMIT:-600}" <<'E'
x=$PWD/x86
sudo docker run --rm --platform linux/amd64 -u "$(id -u):$(id -g)" -e HOME=/tmp -e JOBS=4 -e VELC_VERIFY_JOBS=4 \
    -e LIMIT="$limit" -v "$x:$x" -w "$x/$dir" "$image" bash -c "$command" </dev/null
E
