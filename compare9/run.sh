#!/usr/bin/env bash
set -euo pipefail
mkdir -p target/compare9
out=$PWD/target/compare9
arch=$(uname -m)
prev=
for r in 5e4bd9d6 dd8d1d22 6e0fe19e 07374aa7 b625a651 99bcba38; do
    if [[ $prev ]]; then command git apply --whitespace=nowarn "compare9/$prev.patch"; fi
    sha256sum -c --quiet "compare9/$r.sha"
    echo "checked $r $arch"
    dir=$out/$r
    mkdir "$dir"
    if [[ $arch == x86_64 ]]; then
        python3 tools/lab/quick.py
        bash tools/quick-build.sh default > "$dir/log" 2>&1 || { tail -18 "$dir/log"; exit 1; }
        read -ra names <<< "$(python3 verification/components.py members) ldso.o crt1.o Scrt1.o rcrt1.o"
        for name in "${names[@]}"; do cp "target/velc/$name" "$dir/"; done
    else
        python3 tools/aarch64/build.py --verus "$VERUS" --out "$dir" --jobs 4 > "$dir/log" 2>&1 || { tail -18 "$dir/log"; exit 1; }
    fi
    size -t "$dir"/*.o |tail -1
    if [[ $prev ]]; then
        python3 tools/structure/moved.py objects "$dir" "$out/$prev" > "$dir/diff" || { tail -10 "$dir/diff"; exit 1; }
        echo "$r -> $prev: $(tail -1 "$dir/diff")"
        diff <(cd "$dir"; ls *.o) <(cd "$out/$prev"; ls *.o)
        for f in "$dir"/*.o; do cmp "$f" "$out/$prev/${f##*/}"; done
    fi
    prev=$r
done
