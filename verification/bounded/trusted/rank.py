#!/usr/bin/env python3
"""Print an inventory ranked by possibly dependent public entries.

Use the checked-in verdicts, not new verdicts. A public name counts once even
if it reaches a leaf on both CPUs. The primary count uses names with at least
one Verus-proven verdict on the reaching target; the second includes partial
Verus coverage. Name-based reachability is a triage signal, not a dependency
proof. In particular, zero is not evidence of independence: indirect calls,
ghost-only dependencies and macro expansions can be missing. A recorded test
is function-level evidence, not credit for every clause or unsafe operation.
The evidence column reads trust-annotations.tsv, checks/pbt.tsv and
checks/fuzz.tsv; it does not ingest mutation or external CI logs.
"""
import collections
import csv
import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[3]
sys.dont_write_bytecode = True
sys.path.insert(0, str(ROOT / "verification"))
import proof_map as graph

KINDS = {"external-body", "external-spec", "assume-specification", "unsafe-fn", "unsafe-block",
         "unsafe-extern", "unsafe-impl", "asm", "global-asm", "naked-asm", "tracked-assume-new", "ghost-assume-new"}


def tsv(name):
    with (ROOT / "docs/porting" / name).open(newline="") as stream:
        return list(csv.DictReader(stream, delimiter="\t", quoting=csv.QUOTE_NONE))


def rank(rows, pins, hits):
    """Return both counts and the original row key, keeping distinct unsafe sites."""
    ranked = []
    pinned = collections.Counter((path, name) for path, pin in pins.items() for name in pin.get("external_bodies", ()))
    for row in rows:
        kind = row["kind"]
        if kind not in KINDS or row["verus"] == graph.ledger.PROVEN or row["context"].startswith(("test", "kani")):
            continue
        path, _ = row["location"].rsplit(":", 1)
        name = row["function"]
        pin = (path, name.rsplit("::", 1)[-1])
        in_snapshot = kind == "external-body" and pin in pinned
        if in_snapshot:
            pinned[pin] = 0
        if kind == "assume-specification" and "assumed_from_entries" in pins.get(path, {}):
            in_snapshot = True
        arches = graph.ledger.ARCHES if row["arch"] == "common" else (row["arch"],)
        identity = row["key"] if kind == "assume-specification" else name
        proven, partial = (set().union(*(hits[path, identity, arch][i] for arch in arches)) for i in range(2))
        ranked.append((len(proven), len(proven | partial), "yes" if in_snapshot else "-", row["key"]))
    # A pin can name a body whose source is not in the shipped ledger at all.
    for (path, name), count in pinned.items():
        if count:
            ranked.append((0, 0, "yes", f"{path}:{name}:external-body:pin-only ({count})"))
    return sorted(ranked, key=lambda r: (-r[0], -r[1], r[3]))


def evidence(basis, tested):
    if "; bounded Kani " in basis:
        return "Kani model" if "native-tested" in basis else "Kani"
    if tested or "; native " in basis:
        return "test"
    return "unlisted in annotations/pbt/fuzz"


def main():
    everything = graph.Everything(graph.entries())
    rows = tsv("trust-ledger.tsv")
    hits = collections.defaultdict(lambda: (set(), set()))
    contract_file = "crates/velc-base/src/contracts.rs"
    linked = graph.contracts.entries((ROOT / contract_file).read_text())
    assumptions = sorted((int(r["location"].rsplit(":", 1)[1]), r["key"]) for r in rows
                         if r["location"].startswith(contract_file + ":") and r["kind"] == "assume-specification")
    by_kind = dict(zip(("plain", "safe", "unsafe"), (key for _, key in assumptions), strict=True))
    for entry in tsv("proof-map.tsv"):
        symbol, arch = entry["function"], entry["arch"]
        verdicts = [entry[k] for k in ("safety", "result", "termination")]
        proven = graph.PROVEN in verdicts
        if not proven and not any(v.startswith(graph.PARTLY + ":") for v in verdicts):
            continue
        _, edges, _, _ = everything.closure(symbol, arch)
        if not any(everything.verified(k) for _, k in edges):
            continue
        for unit, key in edges:
            hits[key[0], everything.function(key)["path"], arch][not proven].add(symbol)
            # Each linked call uses one arm of the declaration macro. Keep
            # those three rows separate even though they share a macro name.
            if everything.verified(key):
                for callee in unit.calls(key):
                    if isinstance(callee, str) and callee in linked and callee in unit.linked:
                        hits[contract_file, by_kind[linked[callee]], arch][not proven].add(symbol)
    pins = json.loads((ROOT / "verification/reviewed.json").read_text())
    annotations = {r["key"]: r for r in tsv("trust-annotations.tsv")}
    checked = collections.defaultdict(set)
    for file in ("checks/pbt.tsv", "checks/fuzz.tsv"):
        for receipt in tsv(file):
            if receipt["result"] == "ok":
                checked[receipt["place"]].add(receipt["check"])
    places = {r["key"]: f"{r['location'].rsplit(':', 1)[0]}:{r['function']}" for r in rows}
    print("proven name count\twith partly checked\treviewed body\tkey\tevidence in annotations/pbt/fuzz\tchecks\tannotation basis")
    for proven, partial, pin, key in rank(rows, pins, hits):
        basis = annotations.get(key, {}).get("basis", "-")
        tested = sorted(checked.get(places.get(key), ()))
        print(proven, partial, pin, key, evidence(basis, tested), "; ".join(tested) or "-", basis, sep="\t")


if __name__ == "__main__":
    main()
