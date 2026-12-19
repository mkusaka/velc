"""Compare both stdout and stderr byte-for-byte without saving either payload."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import selectors
import subprocess
import time

CHUNK = 65536
PROFILES = {
    "mb": (0, 334425240, (9892625).to_bytes(8, "little"), (), {}),
    "strftime": (40, 303849000, None, (), {"LC_ALL": "C"}),
    "civil": (31, 149587849, None, ("records",), {}),
    "timezone": (32, 75715680, None, (), {}),
}


def compare(commands, deadline_seconds, expected_size, expected_tail,
            expected_exit=0, environment=None):
    children = []
    select = selectors.DefaultSelector()
    streams = [[], []]
    buffers = [[bytearray(), bytearray()] for _ in range(2)]
    ends = [[False, False] for _ in range(2)]
    count = [0, 0]
    first_difference = [None, None]
    tail = b""
    digest = hashlib.sha256()
    deadline = time.monotonic() + deadline_seconds
    try:
        for arm, command in enumerate(commands):
            child = subprocess.Popen(command, env={"BOOT_TEST": "fixture", **(environment or {})},
                                     stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                                     stderr=subprocess.PIPE)
            children.append(child)
            for kind, pipe in enumerate((child.stdout, child.stderr)):
                streams[kind].append(pipe)
        while True:
            for kind in range(2):
                a, b = buffers[kind]
                n = min(len(a), len(b))
                if n:
                    part = a[:n]
                    if part != b[:n] and first_difference[kind] is None:
                        first_difference[kind] = count[kind]
                    count[kind] += n
                    if kind == 0:
                        digest.update(part)
                        tail = (tail + part)[-8:]
                    del a[:n]
                    del b[:n]
                for arm, pipe in enumerate(streams[kind]):
                    active = not ends[kind][arm] and len(buffers[kind][arm]) < CHUNK
                    if ends[kind][1-arm] and not buffers[kind][1-arm] and buffers[kind][arm]:
                        if first_difference[kind] is None:
                            first_difference[kind] = count[kind]
                        buffers[kind][arm].clear()
                        active = not ends[kind][arm]
                    if active and pipe not in select.get_map():
                        select.register(pipe, selectors.EVENT_READ, (kind, arm))
                    elif not active and pipe in select.get_map():
                        select.unregister(pipe)
            if all(all(row) for row in ends):
                break
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise ValueError("comparison timed out")
            if not select.get_map():
                raise ValueError("comparator made no read progress")
            for key, _ in select.select(remaining):
                kind, arm = key.data
                buf = buffers[kind][arm]
                data = os.read(key.fd, CHUNK - len(buf))
                if data:
                    buf.extend(data)
                else:
                    ends[kind][arm] = True
        statuses = tuple(child.wait(timeout=max(0, deadline-time.monotonic()))
                         for child in children)
        if statuses != (expected_exit, expected_exit):
            raise ValueError(f"statuses musl={statuses[0]} velc={statuses[1]}, expected {expected_exit}")
        for name, offset in zip(("stdout", "stderr"), first_difference, strict=True):
            if offset is not None:
                raise ValueError(f"{name} mismatch at or after byte {offset}")
        if count[0] != expected_size or (expected_tail is not None and tail != expected_tail):
            raise ValueError(f"stdout shape mismatch: {count[0]} bytes, tail {tail.hex()}")
        return {
            "musl": statuses[0], "velc": statuses[1], "expected_exit": expected_exit,
            "stdout_bytes": count[0], "stdout_sha256": digest.hexdigest(),
            "stdout_tail_hex": tail.hex(), "stderr_bytes": count[1],
        }
    finally:
        select.close()
        for child in children:
            if child.poll() is None:
                child.kill()
        for child in children:
            child.wait()
            child.stdout.close()
            child.stderr.close()


def main():
    p = argparse.ArgumentParser()
    p.add_argument("profile", choices=PROFILES)
    p.add_argument("musl")
    p.add_argument("velc")
    p.add_argument("receipt", type=Path)
    args = p.parse_args()
    status = args.receipt.with_suffix(".status.json")
    status.unlink(missing_ok=True)
    args.receipt.unlink(missing_ok=True)
    expected, size, tail, argv, environment = PROFILES[args.profile]
    try:
        result = compare(((args.musl, *argv), (args.velc, *argv)), 10, size,
                         tail, expected, environment)
    except (ValueError, subprocess.TimeoutExpired) as error:
        p.exit(1, f"{args.profile}: {error}\n")
    count, digest = result["stdout_bytes"], result["stdout_sha256"]
    args.receipt.write_text(
        f"{digest}  musl.stdout\n{digest}  velc.stdout\n"
        f"{count} musl.stdout\n{count} velc.stdout\n{2*count} total\n"
    )
    status.write_text(json.dumps({"module": args.profile, **result}, sort_keys=True) + "\n")
    print(count)


if __name__ == "__main__":
    main()
