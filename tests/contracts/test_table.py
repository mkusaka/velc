"""Negative fixtures for contract and mutation assignments, independent of the ledger."""
from pathlib import Path
from tempfile import TemporaryDirectory
from types import SimpleNamespace
from unittest.mock import patch

import table

text = table.TESTS.read_text()
checks = table.written()
assert not (errors := table.mutation_rows(text, checks)), errors
own = next(r for r in text.splitlines() if r.startswith("core\t") and r.endswith(" 200 {unit}"))
seq = next(r for r in text.splitlines() if r.endswith(" sequences/search_refuses"))
forward = next(r for r in text.splitlines() if r.endswith(" velc-thread/rwlock_objects"))
for row, bad in [(own, "typo" + own), (own, own.removesuffix(" {unit}")),
                 (seq, seq.replace("search\t", "execpath\t")), (forward, forward.rsplit(" ", 1)[0]),
                 (forward, "#" + forward), (forward, "x" + forward), (forward, forward + "\n" + forward),
                 (forward, forward.replace("\ttest\t", " test\t"))]:
    assert table.mutation_rows(text.replace(row, bad), checks), bad
    print("rejected:", bad)

source = table.Source.__new__(table.Source)
caller = "crates/velc-test/src/left.rs"
right = "crates/velc-test/src/right.rs"
spec = lambda body: {"path": "same", "ghost": True, "contract": body, "digest": body}
local, other = "spec fn same () { false }", "spec fn same () { true }"
functions = {"same": [(caller, spec(local)), (right, spec(other))]}
source.names = SimpleNamespace(members={"test": {caller, right}}, mounted={},
                               facts={caller: {"imports": [("renamed", "super::right::same")]}, right: {"imports": []}},
                               of=lambda _: {"fn": functions})
for expression, expected in (("right :: same ()", other), ("renamed ()", other), ("same ()", local)):
    contract = f"fn trusted () ensures {expression}"
    assert source.whole(caller, contract) == [contract, expected], expression
print("same-named spec and import alias resolved")


def rejects(call, expected):
    try:
        call()
    except SystemExit as error:
        assert expected in str(error), error
    else:
        raise AssertionError(f"accepted {expected}")


with TemporaryDirectory() as scratch:
    directory = Path(scratch)
    index = directory / "contracts.tsv"
    line = "place\tcommon\tdigest\tcheck\t\n"
    index.write_text("\t".join(table.HEAD) + "\n" + line + line)
    with patch.object(table, "TABLE", index):
        rejects(table.read, "duplicate contract: place common")
    checks_dir = directory / "checks"
    checks_dir.mkdir()
    (checks_dir / "check.rs").write_text("//! hooks: unit standalone\ncheck!(twice, A);\ncheck!(twice, B);\n")
    with patch.object(table, "HERE", directory):
        rejects(table.written, "unit/twice: twice")
print("duplicate contract row and same-file check rejected")
