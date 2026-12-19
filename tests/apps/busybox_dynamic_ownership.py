"""Verify a blocked upstream applet uses the same ELF and only its selected runtime."""
import errno
import json
import os
from pathlib import Path
import subprocess
import sys
import time

out, velc, musl = (Path(s).resolve() for s in sys.argv[1:])
exe = (out / "elf").resolve()
chosen = out / "chosen"
observed = {}


def identity(filename):
    st = filename.stat()
    return st.st_dev, st.st_ino


def mapped(pid):
    found = set()
    for row in Path(f"/proc/{pid}/maps").read_text().splitlines():
        _, perm, _, device, ino, *rest = row.split(maxsplit=5)
        if "x" in perm and "w" in perm:
            raise RuntimeError("writable executable mapping")
        if rest and rest[0].startswith("/"):
            major, minor = (int(x, 16) for x in device.split(":"))
            found.add((os.makedev(major, minor), int(ino)))
    return found


for name, loader in (("musl", musl), ("velc", velc)):
    if chosen.is_symlink():
        chosen.unlink()
    chosen.symlink_to(loader)
    expected = {identity(loader), identity(exe)}
    if len(expected) != 2 or identity(chosen) != identity(loader):
        raise RuntimeError("private provider selection")
    p = subprocess.Popen(["cat"], executable=exe, stdin=subprocess.PIPE,
                         stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                         env={"LC_ALL": "C"}, cwd=out)
    try:
        deadline = time.monotonic() + 3
        while True:
            if p.poll() is not None:
                raise RuntimeError(f"early exit: {p.returncode}")
            actual = mapped(p.pid)
            if actual == expected:
                break
            if time.monotonic() >= deadline:
                raise RuntimeError(f"unexpected file mappings: {actual} != {expected}")
        data, err = p.communicate(b"live loader identity\n", timeout=3)
        if (p.returncode, data, err) != (0, b"live loader identity\n", b""):
            raise RuntimeError("runtime mapping handshake failed")
        observed[name] = ["elf", "libc.so"]
    finally:
        if p.poll() is None:
            p.kill()
        p.wait()

(out / "provider-maps.json").write_text(json.dumps(observed, indent=2) + "\n")
print(out.name, "matched executable + interpreter inodes and W^X", observed)

chosen.unlink()
try:
    try:
        subprocess.run(["echo"], executable=exe, check=True, env={"LC_ALL": "C"})
    except OSError as ex:
        if ex.errno != errno.ENOENT:
            raise
    else:
        raise RuntimeError("ELF executed without private PT_INTERP")
finally:
    chosen.symlink_to(velc)
(out / "missing-interpreter.json").write_text(json.dumps({"execve_errno": errno.ENOENT}) + "\n")
