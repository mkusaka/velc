#!/usr/bin/env bash
# On-demand translation-validation trial on a disposable Ubuntu 24.04 ARM runner.
set -euo pipefail
[[ $(uname -sm) == 'Linux aarch64' ]]
root=$PWD
verus=$(realpath -- "${1:?Verus directory}")
work=$(realpath -m -- "${2:?scratch directory}")
mkdir -p "$work"
version='23.1.8~++20261215074230+8bd1f7f0e771-1~exp1~20261215074251.108'
commit=a68009c9e81575bdcc249d3cc534514a76112221
start=$SECONDS
cd "$work"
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
mkdir -p alive2
if [[ ! -f alive2/CMakeLists.txt ]]; then tar -xzf alive2.tgz -C alive2 --strip-components=1; fi
printf '%s\n' '#!/bin/sh' "[ \"\$1\" != describe ] || { echo v23.0-$commit; exit; }" 'exec git "$@"' >release-version
chmod +x release-version
cmake -G Ninja -S alive2 -B build -DBUILD_LLVM_UTILS=ON -DCMAKE_BUILD_TYPE=Release \
    -DGIT_EXECUTABLE="$work/release-version" -DLLVM_DIR=/usr/lib/llvm-23/lib/cmake/llvm
cmake --build build --target alive-tv --parallel 4
printf 'Alive2 and dependencies ready in %ds\n' "$((SECONDS-start))"
start=$SECONDS
cd "$root"
source=crates/velc-ctype/src/lib.rs
flags=(--crate-type=lib --crate-name velc_ctype --edition=2021 -Cpanic=abort --emit=llvm-ir
    --extern "vstd=$verus/libvstd.rlib" -L "dependency=$verus" -Ccodegen-units=1 -Crelocation-model=pic)
# Keep rustc's ABI attributes and MIR passes fixed; vary only LLVM's passes.
rustc "${flags[@]}" -Copt-level=3 -Cno-prepopulate-passes "$source" -o "$work/ctype0.ll"
rustc "${flags[@]}" -Copt-level=3 "$source" -o "$work/ctype3.ll"
python3 - "$source" "$work" <<'PY'
from pathlib import Path
import shutil
import sys
src, dst = map(Path, sys.argv[1:])
text = src.read_text()
needle = 'if 48<=c&&c<=57 {1} else {0}'
assert text.count(needle) == 1
(dst / 'wrong.rs').write_text(text.replace(needle, 'if 48<=c&&c<=56 {1} else {0}'))
shutil.copyfile(src.with_name('table.rs'), dst / 'table.rs')
PY
rustc "${flags[@]}" -Copt-level=3 "$work/wrong.rs" -o "$work/wrong.ll"
cd "$work"
for fn in isdigit tolower toupper; do
    llvm-extract-23 --func="$fn" ctype0.ll -o before.bc
    llvm-extract-23 --func="$fn" ctype3.ll -o after.bc
    timeout 30s build/alive-tv before.bc after.bc | tee "$fn.log"
    grep -q '^  1 correct transformations$' "$fn.log"
    grep -q '^  0 incorrect transformations$' "$fn.log"
    grep -q '^  0 Alive2 errors$' "$fn.log"
done
llvm-extract-23 --func=isdigit ctype0.ll -o before.bc
llvm-extract-23 --func=isdigit wrong.ll -o wrong.bc
status=0
timeout 30s build/alive-tv before.bc wrong.bc | tee wrong.log || status=${PIPESTATUS[0]}
(( status < 124 ))
grep -q '^  1 incorrect transformations$' wrong.log
grep -q 'Value mismatch' wrong.log
printf 'Three ctype refinements and a wrong digit cutoff in %ds\n' "$((SECONDS-start))"
