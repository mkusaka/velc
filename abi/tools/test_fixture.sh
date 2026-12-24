#!/bin/sh
set -eu
cd "$(dirname "$0")"
work=$(mktemp -d ./fixture.XXXXXXXX)
trap 'rm -rf "$work"' EXIT HUP INT TERM
cc=${CC:-cc}
cat > "$work/base.c" <<'C'
__thread int tls_data;
int data = 42;
__attribute__((weak)) int fn(void) { return data; }
__attribute__((visibility("hidden"))) int invisible(void) { return 11; }
C
cat > "$work/changed.c" <<'C'
long tls_data;
long data = 42;
int fn(void) { return 17; }
int extra;
C
printf '%s\n' 'V1 { global: fn; };' > "$work/base.map"
printf '%s\n' 'V2 { global: fn; };' > "$work/changed.map"
for variant in base changed; do
  "$cc" -fPIC -c "$work/$variant.c" -o "$work/$variant.o"
  ar crs "$work/$variant.a" "$work/$variant.o"
  "$cc" -nostdlib -shared "-Wl,-soname,libfixture-$variant.so" "-Wl,--version-script=$work/$variant.map" "$work/$variant.o" -o "$work/$variant.so"
  ./abi_surface.py manifest --label "fixture $variant" --static "$work/$variant.a" \
    --dynamic "$work/$variant.so" > "$work/$variant.json"
done
./abi_surface.py compare "$work/base.json" "$work/base.json" > "$work/positive.json"
status=0
./abi_surface.py compare "$work/base.json" "$work/changed.json" > "$work/negative.json" || status=$?
test "$status" -eq 1
./abi_surface.py manifest --label "static only" --static "$work/base.a" > "$work/static_only.json"
status=0
./abi_surface.py compare "$work/base.json" "$work/static_only.json" > "$work/missing.json" || status=$?
test "$status" -eq 1
python3 - "$work" <<'PY'
import json, pathlib, sys
d = pathlib.Path(sys.argv[1])
def read(name):
    return json.loads((d / f"{name}.json").read_text())
assert read("positive")["symbol_surface_pass"]
assert read("missing")["surfaces"]["dynamic"] == {"missing_artifact": True}
assert not read("negative")["symbol_surface_pass"]
static = read("negative")["surfaces"]["static"]
assert static["changed"].keys() == {"data", "fn", "tls_data"}
assert static["extra"] == ["extra"]
assert static["missing"] == []
dynamic = read("negative")["surfaces"]["dynamic"]
assert dynamic["changed"].keys() == {"data", "tls_data"}
assert dynamic["extra"] == ["V2", "extra", "fn@@V2"]
assert dynamic["missing"] == ["V1", "fn@@V1"]
assert read("negative")["surfaces"]["dynamic"]["dynamic_metadata_changed"]["soname"]["reference"] == ["libfixture-base.so"]
for surface in read("base")["surfaces"].values():
    assert "invisible" not in surface["symbols"]
print("positive + missing dynamic + negative TLS/data/weak/versioned-symbol/SONAME fixture: PASS")
PY
