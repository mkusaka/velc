#!/usr/bin/env bash
# Watch freshly created private fixture directories only; no system monitoring.
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
r=$(realpath "${1:-target/velc}")
m="$MUSL_PREFIX/bin/musl-gcc"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
"$m" -O2 -fPIE -Wall -Wextra -Werror -c tests/inotify/smoke.c -o "$d/app.o"
"$m" -static -no-pie "$d/app.o" -o "$d/musl"
ld -static -z noexecstack -Map "$d/archive.map" "$r/crt1.o" "$d/app.o" "$r/libvelc.a" -o "$d/velc"
grep -Fq 'libvelc.a(inotify.o)' "$d/archive.map";[[ -z $(nm -u "$d/velc") ]]
! readelf -lWd "$r/libc.so"|grep -Eq 'NEEDED|INTERP'
ar p "$r/libvelc.a" inotify.o >"$d/inotify-release.o"
! nm -a "$d/inotify-release.o"|grep -q '__velc_inotify_fixture_sys'
"$m" -pie "-Wl,--dynamic-linker,$d/loader" "$d/app.o" -o "$d/owned"
[[ $(readelf -dW "$d/owned"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p') == libc.so ]]
before=$(sha256sum "$d/owned")
for owner in musl velc;do
  so="$MUSL_SO";if [[ $owner == velc ]];then so="$r/libc.so";fi
  ln -sfn "$(realpath "$so")" "$d/loader"
  for form in static owned;do
    exe="$d/$owner";if [[ $form == owned ]];then exe="$d/owned";fi
    w="$d/$owner-$form-base";mkdir "$w";rc=0
    (cd "$w"&&timeout --kill-after=2 12 env -i LC_ALL=C "$exe")>"$w/out"||rc=$?
    [[ $rc == 82 && $(sha256sum "$d/owned") == "$before" ]];cmp "$d/musl-static-base/out" "$w/out"
  done
done
src=crates/velc-inotify/src/standalone.rs
flags=(--crate-name velc_inotify --crate-type lib --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -D warnings)
cfg=(--cfg velc_inotify_fixture)
verus --output-json --compile "${flags[@]}" "${cfg[@]}" -o "$d/inject.o" "$src" >"$d/inject.json"
python3 verification/static.py inotify "$d/inject.json"
rustc "${flags[@]}" "${cfg[@]}" --extern "vstd=$VERUS_DIR/libvstd.rlib" -L "dependency=$VERUS_DIR" -o "$d/normal.o" "$src"
cmp "$d/inject.o" "$d/normal.o"
"$m" -O2 -fPIE -Wall -Wextra -Werror -c tests/inotify/fallback.c -o "$d/fallback.o"
ld -static -z noexecstack "$r/crt1.o" "$d/fallback.o" "$d/inject.o" "$r/libvelc.a" -o "$d/fallback"
rc=0;timeout --kill-after=2 12 env -i LC_ALL=C "$d/fallback" >"$d/fallback.out"||rc=$?;[[ $rc == 83 ]]
sed 's/{flags==0 \&\& err(r)==38}/{flags!=0 \&\& err(r)==38}/' "$src" >"$d/mutation.rs"
if verus --output-json --compile "${flags[@]}" -o "$d/mutation.o" "$d/mutation.rs" >"$d/mutation.json" 2>"$d/mutation.err";then exit 1;fi
[[ ! -f "$d/mutation.o" ]];grep -q 'postcondition not satisfied' "$d/mutation.err"
for lang in c c++;do
 if [[ $lang == c ]];then compiler=cc;std=c11;else compiler=c++;std=c++17;fi
 "$compiler" -x "$lang" -std="$std" -D_GNU_SOURCE -nostdinc -Iabi/musl/include -Werror -Wall -Wextra -c tests/inotify/sdk.c -o "$d/sdk-$lang.o"
 [[ $(nm -u "$d/sdk-$lang.o"|awk '{print $2}'|sort|xargs) == 'inotify_add_watch inotify_init inotify_init1 inotify_rm_watch' ]]
done
echo "PASS native inotify: same-object static and owned PIE on private fixtures, actual legacy syscall after local ENOSYS and proof mutation rejection"
