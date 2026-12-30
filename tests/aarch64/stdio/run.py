#!/usr/bin/env python3
"""Compare random sequences of stream operations with musl.

One object is linked with each library. Sequences run in parallel ranges; a
failed worker or a sequence without its completion record fails the run.
"""
import argparse
import collections
import json
import os
import pathlib
import platform
import signal
import subprocess
import tempfile
import time

HERE = pathlib.Path(__file__).resolve().parent


def split(text, first, size):
    out = {}
    for block in text.split("== ")[1:]:
        seed = int(block.split(" ", 1)[0])
        if seed in out or not block.endswith(f"\ndone {seed}\n"):
            raise SystemExit(f"duplicate or incomplete sequence {seed}")
        out[seed] = block.splitlines()[:-1]
    if out.keys() != set(range(first, first + size)):
        raise SystemExit(f"wrong sequence range starting at {first}")
    return out


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--musl", type=pathlib.Path, required=True, help="musl install prefix")
    p.add_argument("--velc", type=pathlib.Path, required=True, help="lib directory made by sdk.py")
    p.add_argument("--first", type=int, default=0)
    p.add_argument("--count", type=int, default=20000)
    p.add_argument("--jobs", type=int, default=5)
    p.add_argument("--show", type=int, default=12)
    p.add_argument("--out", type=pathlib.Path)
    a = p.parse_args()
    for joined in ("== 3 a\nXdone 3\n", "== 3 a\ndone 3"):  # nothing may share the line that is dropped
        try:
            split(joined, 3, 1)
        except SystemExit:
            continue
        raise AssertionError(joined)
    assert split("== 3 a\nb\ndone 3\n", 3, 1) != split("== 3 a\nc\ndone 3\n", 3, 1)
    if platform.machine() != "aarch64":
        raise SystemExit("native aarch64 required")
    with tempfile.TemporaryDirectory(prefix="velc-stdio-") as work:
        work = pathlib.Path(work)
        for side, lib in (("musl", a.musl / "lib"), ("velc", a.velc)):
            ends = [lib / "crti.o", lib / "crtn.o"] if side == "musl" else []
            subprocess.run(["gcc", "-O1", "-w", "-fno-builtin", "-nostdinc", "-isystem", a.musl / "include", "-static",
                            "-no-pie", "-nostdlib", "-o", work / side, lib / "crt1.o", HERE / "ops.c", *ends,
                            "-Wl,--start-group", lib / "libc.a", "-lgcc", "-Wl,--end-group"], check=True)
        size = -(-a.count // a.jobs)
        results = {"musl": {}, "velc": {}}
        codes = collections.Counter()
        for side in results:  # one after the other, so timers see the same load
            running = []
            for n in range(a.jobs):
                place = work / f"{side}{n}"
                place.mkdir()
                output = open(work / f"{side}{n}.out", "wb")
                running.append((output, subprocess.Popen([work / side, str(a.first + n * size), str(size), place],
                                                         stdout=output, stderr=subprocess.DEVNULL,
                                                         start_new_session=True)))
            end = time.monotonic() + 60
            for output, job in running:
                try:
                    code = job.wait(max(0.1, end - time.monotonic()))
                except subprocess.TimeoutExpired:
                    try:
                        os.killpg(job.pid, signal.SIGKILL)
                    except ProcessLookupError:
                        pass
                    job.wait()
                    code = "timeout"
                codes[side, code] += 1
                output.close()
            if codes[side, 0] != a.jobs:
                raise SystemExit(f"{side} worker failed: {dict(codes)}")
            for n, (output, _) in enumerate(running):
                text = pathlib.Path(output.name).read_text(errors="backslashreplace")
                results[side].update(split(text, a.first + n * size, size))
    total = range(a.first, a.first + size * a.jobs)
    where, shown, different = collections.Counter(), 0, []
    for n in total:
        left, right = results["musl"][n], results["velc"].get(n, ["missing"])
        if left == right:
            continue
        at = next((i for i, pair in enumerate(zip(left, right)) if pair[0] != pair[1]), min(len(left), len(right)) - 1)
        # A callback or an offset belongs to the operation printed after it.
        line = next((text for text in left[at:] if text[0] != " "), left[at])
        what = " ".join(line.split(" = ")[0].split()[:3])
        what = " ".join(w for w in what.split() if not w.isdigit())
        where[f"kind {left[0].split()[2]} {what}"] += 1
        different.append(n)
        if where[f"kind {left[0].split()[2]} {what}"] == 1 and shown < a.show:
            shown += 1
            print(f"sequence {left[0]}")
            for text in left[max(1, at - 4):at]:
                print("       ", text)
            print("    musl", left[at])
            print("    velc", right[at] if at < len(right) else "end")
    print("first differing operation:", dict(where.most_common(30)))
    print(f"{len(total) - len(different)}/{len(total)} sequences same, exit {dict(codes)}")
    if a.out:
        a.out.write_text(json.dumps({"sequences": len(total), "different": different}, indent=1) + "\n")
    return bool(different)


if __name__ == "__main__":
    raise SystemExit(main())
