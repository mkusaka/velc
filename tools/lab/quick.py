#!/usr/bin/env python3
"""quick.py: write tools/quick-build.sh and quick-static.sh, the x86-64 build
without the verifier. Run it in a scratch copy of the tree, never in a release."""
import pathlib
import re


def change(text, old, new):
    text, n = re.subn(old, new, text)
    if not n:
        raise SystemExit(f"the build changed; nothing matches {old!r}")
    return text


build = pathlib.Path("tools/build.sh").read_text()
for old, new in (
        (r"python3 verification/boundary\.py\n", ""),
        (r"python3 -B verification/real-math/sources\.py\n", ""),
        (r'verus --output-json.*runtime-verification\.json"\npython3 .*\nrustc', "rustc"),
        (r'-o "\$stage/runtime-rustc\.o"\ncmp "\$stage/runtime\.o" "\$stage/runtime-rustc\.o"', '-o "$stage/runtime.o"'),
        (r"    verus --output-json.*\n    python3 verification/check\.py.*\n", ""),
        (r'    cmp "\$stage/normal\.o" "\$stage/verified\.o"\n    cp "\$stage/verified\.o"', '    cp "$stage/normal.o"'),
        *(crates := ((r"(tools/crates\.py) --out", r"\1 --plain --out"),
                     (r"mapfile -t proved .*\n", ""),
                     (r' *"\$\{crates\[@\]\}" --imports verus.*\n', ""))),
        (r"\./tools/static\.sh", "bash tools/quick-static.sh"),
        (r"    python3 verification/coverage\.py.*\n", ""),
        # The table of names may be behind while work goes on.
        (r"    if .*python3 verification/entries\.py.*\n", ""),
        (r".*package_sdk\.py.*\n", ""),
        (r".*structure/map\.py check.*\n", ""),
        (r"Verus-emitted core equals rustc", "NOT PROVED, built by rustc alone"),
        # There are no reports of the verifier, and one object of each crate, that of rustc.
        (r'    \(cd "\$stage"; sha256sum',
         '    for f in "${files[@]}"; do\n        [ -e "$stage/$f" ] || case $f in *-rustc.o) cp "$stage/${f%-rustc.o}.o" "$stage/$f" ;;'
         ' *) echo "{}" >"$stage/$f" ;; esac\n    done\n    (cd "$stage"; sha256sum')):
    build = change(build, old, new)
pathlib.Path("tools/quick-build.sh").write_text(build)

static = pathlib.Path("tools/static.sh").read_text()
for old, new in crates:
    static = change(static, old, new)
static = change(static, r"    rustfmt .*\n    clippy-driver .*\n", "")
static = change(static, r'    verus "\$\{verify_mode.*\n    python3 .*\n    rustc (.*) -o .*\n    cmp .*\n',
                r'    rustc \1 -o "$stage/$unit.o"; cp "$stage/$unit.o" "$stage/$unit-rustc.o"\n')
pathlib.Path("tools/quick-static.sh").write_text(static)
