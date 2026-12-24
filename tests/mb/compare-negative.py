"""Injected outcomes must not be classified as binary parity."""
import sys
from compare import compare


def cmd(text):
    return [sys.executable, "-c", text]


def rejects(a, b, diagnostic, seconds=2):
    try:
        compare((cmd(a), cmd(b)), seconds, 8, b"12345678")
    except ValueError as error:
        assert diagnostic in str(error), error
    else:
        raise AssertionError(f"incorrectly accepted: {diagnostic}")


ok = "import os; os.write(1,b'12345678')"
assert compare((cmd(ok), cmd(ok)), 2, 8, b"12345678")["stdout_bytes"] == 8
rejects(ok, "import os; os.write(1,b'12345679')", "stdout mismatch")
rejects(ok, "import os; os.write(1,b'1234567')", "stdout mismatch")
rejects(ok, ok + "; os._exit(7)", "statuses musl=0 velc=7")
rejects(ok, ok + "; os.write(2,b'error')", "stderr mismatch")
rejects(ok, "import time; time.sleep(5)", "timed out", 0.2)
partial = "import os; os.write(1,b'12')"
rejects(partial+"; os._exit(19)", partial+"; os._exit(19)", "statuses musl=19 velc=19")
rejects(partial, partial, "stdout shape mismatch")
wrong_tail = "import os; os.write(1,b'12345679')"
rejects(wrong_tail, wrong_tail, "stdout shape mismatch")
for expected in (40, 31, 32):
    child = cmd(ok + f"; os._exit({expected})")
    result = compare((child, child), 2, 8, None, expected)
    assert result["musl"] == result["velc"] == result["expected_exit"] == expected
# A kernel write failure from an intentionally full pseudo-device, not from
# filling storage. Mirror the mb fixture's ordinary failure disposition.
enospc = """
import errno, os
os.write(1,b'12')
try:
    with open('/dev/full','wb',buffering=0) as sink:
        sink.write(b'x')
except OSError as error:
    os._exit(19 if error.errno==errno.ENOSPC else 98)
os._exit(99)
"""
rejects(enospc, enospc, "statuses musl=19 velc=19")
print("PASS mb streaming comparator: bit/short/exit/stderr/timeout/paired-failure/ENOSPC/tail controls")
