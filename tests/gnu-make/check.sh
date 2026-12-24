#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
t=$(realpath "${1:-target/velc}");m="$MUSL_PREFIX/bin/musl-gcc"
arc=$(realpath "${VELC_MAKE_TARBALL:-$VELC_REFS/make-4.4.1.tar.gz}")
[[ $(sha256sum "$arc"|cut -d' ' -f1) == dd16fb1d67bfab79a72f5e8390735c49e3e8e70b4945a15ab1f81ddb78658fb3 ]]
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
out="$ROOT/target/tests/gnu-make";mkdir -p "$out" "$d/build" "$d/home"
tar -xzf "$arc" -C "$d"
[[ $(sha256sum "$d/make-4.4.1/COPYING"|cut -d' ' -f1) == e79e9c8a0c85d735ff98185918ec94ed7d175efc377012787aebcf3b80f0d90b ]]
find "$d/make-4.4.1" -type f -print0|sort -z|xargs -0 sha256sum >"$d/source-before"
(
 cd "$d/build"
 env -i LC_ALL=C HOME="$d/home" PATH=/usr/bin:/bin CC="$m" CFLAGS='-O2 -g0 -fPIE' LDFLAGS=-static \
  ac_cv_header_sys_timeb_h=no ac_cv_header_sys_param_h=no ../make-4.4.1/configure --disable-nls --without-guile >"$out/configure.log" 2>&1
 env -i LC_ALL=C HOME="$d/home" PATH=/usr/bin:/bin make -j"${VELC_MAKE_JOBS:-4}" V=1 >"$out/build.log" 2>&1
)
sha256sum -c --status "$d/source-before"
python3 tests/gnu-make/sdk.py "$ROOT" "$d/build" "$out/build.log" "$d/sdk" "$m"
ar rcsD "$d/libgnu.a" "$d/sdk"/libgnu_a-*.o
ld -static -z noexecstack -Map "$out/native.map" "$t/crt1.o" "$d/sdk"/src_*.o --start-group "$t/libvelc.a" "$d/libgnu.a" --end-group -o "$d/make-native"
grep -Fq 'libvelc.a(makeshim.o)' "$out/native.map";[[ -z $(nm -u "$d/make-native") ]]
for bin in "$d/make-native" "$t/libc.so";do ! readelf -lWd "$bin"|grep -Eq 'NEEDED|INTERP';done
"$m" -pie "-Wl,--dynamic-linker,$d/loader" "$d/sdk"/src_*.o "$d/libgnu.a" -o "$d/make-owned"
for f in wrappers dispatch helper;do "$m" -O2 -fPIE -Wall -Wextra -Werror -c "tests/gnu-make/$f.c" -o "$d/$f.o";done
for f in dispatch helper;do ld -static -z noexecstack "$t/crt1.o" "$d/$f.o" "$t/libvelc.a" -o "$d/$f";done
"$m" -static "$d/wrappers.o" -o "$d/wrappers-musl"
ld -static -z noexecstack "$t/crt1.o" "$d/wrappers.o" "$t/libvelc.a" -o "$d/wrappers-velc"
"$m" -pie "-Wl,--dynamic-linker,$d/loader" "$d/wrappers.o" -o "$d/wrappers-owned"
# Link pinned static Make with the exact 34 SDK-compiled objects as well.
"$m" -static -no-pie "$d/sdk"/src_*.o "$d/libgnu.a" -o "$d/make-sdk-musl"
cc -nostdinc -isystem abi/musl/include -std=c11 -O2 -fPIE -Wall -Wextra -Werror -c tests/gnu-make/parallel.c -o "$d/parallel.o"
"$m" -static -no-pie "$d/parallel.o" -o "$d/parallel-musl"
ld -static -z noexecstack "$t/crt1.o" "$d/parallel.o" "$t/libvelc.a" -o "$d/parallel-velc"
for a in make-owned wrappers-owned;do
 [[ $(readelf -dW "$d/$a"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p') == libc.so ]]
done
before=$(sha256sum "$d/"{make-owned,wrappers-owned})
for i in musl velc;do
 so="$MUSL_SO";app="$d/build/make"
 if [[ $i == velc ]];then so="$t/libc.so";app="$d/make-native";fi
 ln -sfn "$(realpath "$so")" "$d/loader"
 for form in static owned;do
  run="$app";wrap="$d/wrappers-$i"
  if [[ $form == owned ]];then run="$d/make-owned";wrap="$d/wrappers-owned";fi
  w="$d/$i-$form";mkdir "$w";cp "$d/"{dispatch,helper} "$w/"
  cat >"$w/Makefile" <<'MK'
SHELL := ./dispatch
.PHONY: all check dry
items := beta alpha alpha
all:
	./helper
dry: check
	./never-run $(sort $(items))
check:
	./never-run $(foreach x,$(sort $(items)),x-$(x))
MK
  (cd "$w";timeout 12 env -i LC_ALL=C HOME="$d/home" "$run" -rR -n dry) >"$out/$i-$form.dry"
  [[ ! -f "$w/result" ]]
  (cd "$w";timeout 12 env -i LC_ALL=C HOME="$d/home" "$run" -rR all) >"$out/$i-$form.recipe"
  grep -Fxq 'owned fixture' "$w/result";cp "$w/result" "$out/$i-$form.result"
  rc=0;(cd "$w";timeout 12 env -i LC_ALL=C HOME="$d/home" "$wrap") >"$out/$i-$form.wrappers"||rc=$?
  [[ $rc == 86 && $(sha256sum "$d/"{make-owned,wrappers-owned}) == "$before" ]]
  for k in dry recipe result wrappers;do cmp "$out/musl-static.$k" "$out/$i-$form.$k";done
 done
done
python3 tests/gnu-make/parallel.py "$d" "$t" "$out"
cp "$d/sdk/upstream-sources.tsv" "$out/"
sha256sum "$arc" "$d/make-4.4.1/COPYING" "$d/"{make-native,make-owned} "$t/"{libvelc.a,libc.so} >"$out/hashes.txt"
cat "$out/velc-owned.wrappers"
echo 'PASS GNU Make 4.4.1: exact cached source, 34 native SDK objects, shell-free dry-run and allowlisted real child in both linkages'
