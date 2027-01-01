#!/usr/bin/env bash
# run.sh TARGET TASK [NAMES...] from a work branch. PARTS=1..4 for mutants.
# The request is public. Only workflow_dispatch accepts shell commands.
set -euo pipefail
branch=$(git symbolic-ref --short HEAD)
[[ $branch == work/* ]] || { echo 'expected a work branch' >&2; exit 2; }
arch=${1:?expected a target}
task=${2:?expected a task}
shift 2
case $arch:$task in
    aarch64:bounded|aarch64:orders|aarch64:shuttle|aarch64:contracts|aarch64:liveness|aarch64:herd|x86_64:herd|x86_64:bounded) ;;
    *) [[ $arch =~ ^(x86_64|aarch64)$ && $task =~ ^(verify|mutants|suites|asm)$ ]] || exit 2 ;;
esac
[[ $task != asm || $# == 0 ]] || exit 2
parts=${PARTS:-1}
[[ $parts == 1 || ( $task == mutants && $parts =~ ^[2-4]$ ) ]] || exit 2
for name; do [[ $name =~ ^[a-zA-Z0-9_][a-zA-Z0-9_.:-]*$ ]] || exit 2; done
head=$(git rev-parse HEAD)
commit=$(git commit-tree "$head^{tree}" -p "$head" -m "$arch $task $parts${*:+ $*}")
ref=$branch-run/$(date -u +%Y%m%d%H%M%S)-$RANDOM
git push origin "$commit:refs/heads/$ref" >&2
echo "$ref"
