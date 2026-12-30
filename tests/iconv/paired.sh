set -euo pipefail
test -s tests/aarch64/gaps/run.py && test -s "$SDK/lib/crt1.o" && test -s "$SDK/lib/libc.a" && test -s "$MUSL/lib/libc.a" || exit 2
python3 tests/aarch64/gaps/run.py --musl "$MUSL" --velc "$SDK/lib" --jobs 1 --show 160 --out "$WORK/run/log/gaps.json"
