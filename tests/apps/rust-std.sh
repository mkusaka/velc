#!/usr/bin/env bash
# Use rustc's standard target only to produce the application and compiler
# support. The custom linker never forwards rustc's -lc or default paths.
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
triple=x86_64-unknown-linux-musl
if ! rustup target list --installed | grep -Fxq "$triple"; then
    echo "Run make rust-std-target to install the pinned standard-library target" >&2
    exit 2
fi
export VELC_RUST_LIB=$(rustc --print target-libdir --target "$triple")
export VELC_LINK_CORE="$ROOT/target/velc"
out="$ROOT/target/tests/rust-std"
mkdir -p "$out"
ulimit -c 0
for app in hello workload process; do
    mkdir -p "$out/$app"
    (
        cd "$out/$app"
        rustc --target "$triple" --edition 2024 --crate-name "velc_std_$app" \
            -Cpanic=abort -Copt-level=z -Clto=fat -Ccodegen-units=1 \
            -Crelocation-model=static -Clink-self-contained=no \
            -Clinker="$ROOT/tests/apps/rust_linker.py" \
            -D warnings "$ROOT/tests/apps/$app.rs" -o velc
    )
done
python3 - "$out" <<'PY'
import json
from pathlib import Path
import subprocess
import sys
import tempfile

root=Path(sys.argv[1])
expected={"hello":"velc: std hello\n", "workload":"ok:42:αβ:131328\n",
          "process":"local child stdin/stdout/stderr/status matched\n"}
reports={}
for name,stdout in expected.items():
    def execute(impl):
        with tempfile.TemporaryDirectory(dir=root) as cwd:
            proc=subprocess.run([root/name/impl,"42","αβ"],env={"VELC_TEST":"ok","LC_ALL":"C"},
                                cwd=cwd,capture_output=True,timeout=10)
            return proc.returncode,proc.stdout,proc.stderr,sorted(p.name for p in Path(cwd).iterdir())
    reference=execute("musl")
    candidate=execute("velc")
    if reference!=(0,stdout.encode(),b"",[]) or candidate!=reference:
        raise SystemExit(f"{name} execution mismatch: {candidate} / {reference}")
    test=json.loads((root/name/"link.json").read_text())
    reports[name]=dict(**test,exit_status=0,stdout=stdout,stderr="",working_directory_empty=True)
    print(f"PASS Rust std {name}: one fat-LTO object, exact static runtime owners and result")
reports={"target":"x86_64-unknown-linux-musl","rustc":subprocess.check_output(["rustc","-V"],text=True).strip(),
         "profile":"fat LTO; panic abort; size optimization; static non-PIE",
         "scope":"Only these programs, not general Rust standard-library or pthread support.",
         "cases":reports}
(root/"report.json").write_text(json.dumps(reports,indent=2,ensure_ascii=False)+"\n")
PY
