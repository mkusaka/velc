#!/usr/bin/env bash
# Offline: pinned BusyBox checkout, pinned musl prefix, actual velc artifacts.
set -euo pipefail
export LC_ALL=C
[[ $# == 3 ]] || { echo "usage: $0 BUSYBOX_SOURCE MUSL_PREFIX VELC_ARTIFACT_DIR" >&2; exit 64; }
original=$(realpath "$1"); m=$(realpath "$2"); v=$(realpath "$3")
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
rev=be7d1b7b1701d225379bc1665487ed0871b592a5
[[ $(git -C "$original" rev-parse HEAD) == "$rev" ]]
[[ $(git -C "$original" rev-parse 'refs/tags/1_37_0^{commit}') == "$rev" ]]
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cd -- "$d"
bb=$d/busybox; mkdir "$bb"
git -C "$original" archive "$rev" | tar -xf - -C "$bb"
make=(make -s -C "$bb" "CC=$m/bin/musl-gcc" HOSTCC=cc)
{
  "${make[@]}" allnoconfig
  python3 - "$here/../apps/busybox-wide-profile.json" "$bb/.config" <<'CONFIG'
import json, pathlib, sys
profile = json.loads(pathlib.Path(sys.argv[1]).read_text())
path = pathlib.Path(sys.argv[2])
cfg = path.read_text().splitlines()
enable = profile["base"] + profile["extension"] + profile["features"]
enable += ["STATIC", "SH_IS_NONE", "FEATURE_ETC_NETWORKS"]
for key, state in [(k.upper(), True) for k in enable] + [("SHELL_ASH", False), ("SH_IS_ASH", False)]:
    yes, no = f"CONFIG_{key}=y", f"# CONFIG_{key} is not set"
    if cfg.count(yes) + cfg.count(no) != 1:
        raise SystemExit(f"missing or ambiguous switch: {key}")
    cfg[cfg.index(yes) if yes in cfg else cfg.index(no)] = yes if state else no
path.write_text("\n".join(cfg) + "\n")
CONFIG
  "${make[@]}" oldconfig </dev/null
  "${make[@]}" include/autoconf.h </dev/null
} > configure.log 2>&1 || { cat configure.log >&2; exit 65; }
grep -Fx '#define ENABLE_FEATURE_ETC_NETWORKS 1' "$bb/include/autoconf.h" >/dev/null
f=(-Os -ffunction-sections -fdata-sections -fno-pie)
for n in inet_common xconnect xfuncs_printf; do
  "$m/bin/musl-gcc" -include "$bb/include/autoconf.h" -I "$bb/include" -D_GNU_SOURCE -DBB_VER='"1.37.0"' "${f[@]}" -c "$bb/libbb/$n.c" -o "$n.o"
done
readelf -Wr inet_common.o > relocations
grep -E 'R_X86_64_PLT32 .* getnetbyaddr - 4' relocations
"$m/bin/musl-gcc" "${f[@]}" -c "$here/fixture.c" -o fixture.o
objs=(fixture.o inet_common.o xconnect.o xfuncs_printf.o)
sha256sum "${objs[@]}"
"$m/bin/musl-gcc" -static -no-pie -Wl,--gc-sections,--wrap=getnetbyaddr,--wrap=getnameinfo,-Map,musl.map -o musl "${objs[@]}"
ld --gc-sections --wrap=getnetbyaddr --wrap=getnameinfo -Map=velc.map -o velc "$v/crt1.o" "${objs[@]}" "$v/libvelc.a"
grep -F 'libc.a(netname.lo)' musl.map >/dev/null
grep -F '.text.velc.getnetbyaddr' velc.map >/dev/null
for arm in musl velc; do
  ! readelf -lW "$arm" | grep -q INTERP || exit 3
  timeout 5s "./$arm" > "$arm.out"
done
cmp musl.out velc.out
grep -Fx '3 synthetic network-number misses, 3 actual numeric fallbacks, 9 cache hits' velc.out
