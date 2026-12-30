"""Negative fixtures for the mutation assignments, independent of the ledger."""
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
