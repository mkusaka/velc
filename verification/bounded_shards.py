#!/usr/bin/env python3
"""Balance native default bounded checks and require every successful shard."""
import argparse
import json
from pathlib import Path

PARTS = {"x86_64": 2, "aarch64": 3}
WEIGHTS = Path(__file__).with_name("bounded-weights.json")


def catalog(bounded, arch):
    names = [f"{unit}::{name}" for unit, group in bounded.native_harnesses(arch).items()
             for name in group.split()]
    if len(names) != len(set(names)):
        raise ValueError(f"{arch}: duplicate default harness")
    tasks = {name: [] for name in names}
    controls = bounded.ROWS + (bounded.X86_ROWS if arch == "x86_64" else [])
    for i, row in enumerate(controls):
        name = f"{row[0]}::{row[4]}"
        if name in tasks:
            tasks[name].append(i)
    return tasks


def partition(arch, tasks):
    weights = json.loads(WEIGHTS.read_text())[arch]
    load = [0] * PARTS[arch]
    parts = [[] for _ in load]
    costs = {name: weights.get(name, 5 * (1 + len(ids))) for name, ids in tasks.items()}
    for name in sorted(tasks, key=lambda n: (-costs[n], n)):
        part = min(range(len(load)), key=lambda i: (load[i], i))
        parts[part].append(name)
        load[part] += costs[name]
    return parts


def receipt(arch, part, names, controls):
    return {"arch": arch, "part": part, "harnesses": sorted(names), "controls": sorted(controls)}


def verify(bounded, records):
    expected = {}
    for arch, count in PARTS.items():
        tasks = catalog(bounded, arch)
        parts = partition(arch, tasks)
        if len(parts) != count or any(not part for part in parts) or sorted(n for part in parts for n in part) != sorted(tasks):
            raise ValueError(f"{arch}: planned shards do not partition the default suite")
        for i, part in enumerate(parts):
            expected[arch, i] = receipt(arch, i, part, (c for n in part for c in tasks[n]))
    for record in records:
        key = record["arch"], record["part"]
        if key not in expected:
            raise ValueError(f"unexpected or duplicate shard: {key}")
        if record != expected.pop(key):
            raise ValueError(f"{key}: successful checks do not match the planned selection")
    if expected:
        raise ValueError(f"missing successful shards: {sorted(expected)}")


def self_test(bounded):
    records = []
    for arch in PARTS:
        tasks = catalog(bounded, arch)
        for i, names in enumerate(partition(arch, tasks)):
            records.append(receipt(arch, i, names, (c for n in names for c in tasks[n])))
    verify(bounded, records)
    original = next(r for r in records if r["controls"])
    for wrong, reason in (
        (records[:-1], "missing successful shards"),
        (records + records[:1], "duplicate shard"),
        ([{**r, "controls": r["controls"][1:]} if r is original else r for r in records], "do not match"),
        ([{**r, "harnesses": r["harnesses"][1:]} if r is original else r for r in records], "do not match"),
    ):
        try:
            verify(bounded, wrong)
        except ValueError as error:
            if reason not in str(error):
                raise
        else:
            raise AssertionError(f"accepted wrong coverage: expected {reason}")
    print("complete bounded shards accepted; missing, duplicate and incomplete shards refused")


if __name__ == "__main__":
    import bounded

    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("receipts", type=Path, nargs="?")
    cli.add_argument("--self-test", action="store_true")
    args = cli.parse_args()
    if args.self_test:
        self_test(bounded)
    elif args.receipts is not None:
        verify(bounded, (json.loads(p.read_text()) for p in sorted(args.receipts.rglob("selection.json"))))
        print("both native defaults have all harnesses and controls in successful shards")
    else:
        cli.error("supply a receipt directory or --self-test")
