#!/usr/bin/env bash
# On-demand translation-validation trial on a disposable Ubuntu 24.04 ARM runner.
set -euo pipefail
[[ $(uname -sm) == 'Linux aarch64' ]]
root=$PWD
verus=$(realpath -- "${1:?Verus directory}")
cache=$(realpath -m -- "${2:?scratch directory}")
mkdir -p "$cache"
work=$(mktemp -d "$cache/run.XXXXXX")
version='23.1.8~++20261215074230+8bd1f7f0e771-1~exp1~20261215074251.108'
commit=a68009c9e81575bdcc249d3cc534514a76112221
start=$SECONDS
cd "$cache"
fetch() {
    if [[ ! -f $2 ]]; then
        curl -fLsS --retry 2 --proto '=https' --proto-redir '=https' "$1" -o "$2.part"
        mv "$2.part" "$2"
    fi
    printf '%s  %s\n' "$3" "$2" | sha256sum --check --quiet -
}
packages=()
while read -r package sha; do
    file=${package}_${version}_arm64.deb
    fetch "https://apt.llvm.org/noble/pool/main/l/llvm-toolchain-23/$file" "$file" "$sha"
    packages+=("./$file")
done <<'PINS'
libclang-cpp23 65d3c73515428e40ebe4831c5ba5bf8286b1ceb387bf45fa3a9a04aa45bdc3ca
libllvm23 1ba98eb81e42dff8086070cedf06be93f4b3473303c2aa0279f49226ae98a8b5
llvm-23 04a6d0d7ebfa2264af153f46cd440ff0110b6b984e53d806abb1759dc4c0b89a
llvm-23-dev 540cd6830b20f1438bb3ce9ea567568febcf5ff5f4894add29779f62cb8ba141
llvm-23-linker-tools df5d0c677e7c9110521535733e2ddb01ae50472b3ca60f047de556524ab8b2ed
llvm-23-runtime 51bc29e6c7f210529c62bfd88a8ae99e21786682c9598cc569346dda6812473e
llvm-23-tools 329a2e89ea425aebd9d1ad145fcd80a2824282d987ce830f86191cff2d721c58
PINS
sudo apt-get install -y --no-install-recommends ninja-build re2c "${packages[@]}"
fetch "https://codeload.github.com/AliveToolkit/alive2/tar.gz/$commit" alive2.tgz \
    726a23e7fc915611bdad66ad4fc02924c93cf8dc1bf7b1aaf64933e26ec80dd2
# Supply the audited tag to the version banner instead of letting git describe
# mistake the surrounding repository for the extracted release archive.
cd "$work"
mkdir alive2
tar -xzf "$cache/alive2.tgz" -C alive2 --strip-components=1
printf '%s\n' '#!/bin/sh' "[ \"\$1\" != describe ] || { echo v23.0-$commit; exit; }" 'exec git "$@"' >release-version
chmod +x release-version
cmake -G Ninja -S alive2 -B build -DBUILD_LLVM_UTILS=ON -DCMAKE_BUILD_TYPE=Release \
    -DGIT_EXECUTABLE="$work/release-version" -DLLVM_DIR=/usr/lib/llvm-23/lib/cmake/llvm
cmake --build build --target alive-tv --parallel 4
printf 'Alive2 and dependencies ready in %ds\n' "$((SECONDS-start))"
start=$SECONDS
cd "$root"
python3 -B - "$verus" "$work" <<'PY'
from pathlib import Path
import subprocess
import sys
from unittest.mock import patch

sys.path.insert(0, 'tools/aarch64')
import build

verus, out = map(Path, sys.argv[1:])
below = build.crates.of(build.ROOT, out / 'crates', verus)
if below.make(lint=False):
    raise SystemExit('production imports were not sealed')
core = next(unit for unit in build.units(None) if unit[0] == 'core')
real_run = subprocess.run
calls = []


def emit(command, *args, **kwargs):
    if command[:3] != ['rustc', '--crate-name', core[2]]:
        return real_run(command, *args, **kwargs)
    calls.append(command)
    if command.count('--emit=obj') != 1 or command.count('-o') != 1:
        raise SystemExit('production object invocation changed')
    command = command.copy()
    command[command.index('--emit=obj')] = '--emit=llvm-ir'
    dst = command.index('-o') + 1
    command[dst] = str(out / 'before.ll')
    pre = real_run([*command, '-Cno-prepopulate-passes'], *args, **kwargs)
    if pre.returncode:
        return pre
    command[dst] = str(out / 'after.ll')
    return real_run(command, *args, **kwargs)


with patch.object(build.subprocess, 'run', side_effect=emit):
    unit, code, log = build.compile_one(core, out, verus, below)
if code or len(calls) != 1:
    raise SystemExit(f'could not capture production core IR: {unit}, {log}')
PY
printf 'Production core imports and IR ready in %ds\n' "$((SECONDS-start))"
start=$SECONDS
cd "$work"
extract=/usr/lib/llvm-23/bin/llvm-extract
verdict() {
    grep -qx "  $1 correct transformations" "$3"
    grep -qx "  $2 incorrect transformations" "$3"
    grep -qx '  0 failed-to-prove transformations' "$3"
    grep -qx '  0 Alive2 errors' "$3"
}
for fn in isdigit tolower toupper; do
    "$extract" -S --func="$fn" before.ll -o "$fn-before.ll"
    "$extract" -S --func="$fn" after.ll -o "$fn-after.ll"
    if cmp -s <(awk '/^define /,/^}/' "$fn-before.ll") <(awk '/^define /,/^}/' "$fn-after.ll"); then
        echo "no body difference for $fn" >&2; exit 1
    fi
    timeout 30s build/alive-tv "$fn-before.ll" "$fn-after.ll" | tee "$fn.log"
    verdict 1 0 "$fn.log"
done
python3 - <<'PY'
from pathlib import Path
import re
source = Path('isdigit-after.ll').read_text()
mutant, count = re.subn(r'(icmp ult i32 [^,\n]+, )10\b', r'\g<1>9', source)
if count != 1:
    raise SystemExit('expected one optimized digit cutoff')
Path('wrong.ll').write_text(mutant)
PY
status=0
timeout 30s build/alive-tv isdigit-before.ll wrong.ll >wrong.log || status=$?
tee <wrong.log
(( status == 0 || status == 1 ))
verdict 0 1 wrong.log
grep -q 'Value mismatch' wrong.log
grep -q '0x00000039\|#x00000039' wrong.log
printf 'Three production ctype refinements and a wrong digit cutoff in %ds\n' "$((SECONDS-start))"
