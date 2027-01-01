"""Negative fixtures for contract identity and mutation assignments."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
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

sys.path.insert(0, str(table.ROOT / "tools/ledger"))
import ledger

caller = "crates/velc-test/src/lib.rs"
mounted = "crates/velc-test/src/mounted.rs"
source_text = '''
#[path = "mounted.rs"] mod choice;
mod nested {
    mod choice { verus! { pub(super) spec fn same() -> bool { false } } }
    verus! {
        #[verifier::external_body]
        fn trusted() ensures choice::same() {}
    }
}
verus! {
    #[verifier::external_body]
    fn trusted() ensures choice::same() {}
}
'''
with TemporaryDirectory() as scratch:
    root = Path(scratch)
    (root / caller).parent.mkdir(parents=True)
    (root / mounted).write_text("verus! { pub(super) spec fn same() -> bool { true } }")

    def contracts(text):
        (root / caller).write_text(text)
        facts = ledger.scan(root, [caller, mounted])
        ways, mounts = ledger.reach(facts, [("test", caller, set(ledger.ARCHES))], root)
        source = table.Source.__new__(table.Source)
        source.names = ledger.Names(facts, ways, mounts)
        return {f["path"]: source.whole(caller, f["contract"], f["path"].rpartition("::")[0])
                for f in facts[caller]["functions"] if f["name"] == "trusted"}

    control = contracts(source_text)
    assert "{ true }" in " ".join(control["trusted"]) and "{ false }" not in " ".join(control["trusted"])
    assert "{ false }" in " ".join(control["nested::trusted"])
    edited = contracts(source_text.replace("{ false }", "{ !true }"))
    assert table.digest(control["nested::trusted"]) != table.digest(edited["nested::trusted"])
    assert table.digest(control["trusted"]) == table.digest(edited["trusted"])
print("nested spec dependency survives a same-named root path mount")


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
    file = checks_dir / "check.rs"
    header = "//! hooks: unit standalone\n"
    file.write_text(header + "check!(twice, A);\ncheck!(twice, B);\n")
    with patch.object(table, "HERE", directory):
        rejects(table.written, "unit/twice: twice")
        check = "unit/slot"
        place = "crate.rs:slot"
        assigned = {(place, "common"): ["digest", check, ""]}
        aarch64 = '#[cfg(target_arch = "aarch64")]\ncheck!(slot, A);\n'
        x86_64 = '#[cfg(all(target_arch = "x86_64", not(velc_sse2)))]\ncheck!(slot, B);\n'
        file.write_text(header + aarch64 + x86_64)
        both = table.written()
        assert set(both) == {(check, "aarch64"), (check, "x86_64")}, both
        assert not table.coverage_errors(assigned, both)
        file.write_text(header + aarch64 + x86_64.replace("slot", "other"))
        errors = table.coverage_errors(assigned, table.written())
        assert f"{place}: {check} is not run on x86_64" in errors, errors
        assert not any("aarch64" in error for error in errors), errors
        file.write_text(header.replace("standalone", "hooks_aarch64.rs") + "check!(slot, A);\n")
        assert set(table.written()) == {(check, "aarch64")}
        file.write_text(header + '#[cfg(target_arch = "x86_64")]\nmod gated {\n    check!(slot, A);\n}\n')
        rejects(table.written, "check! must be a top-level declaration")
        for body in ("mod nested {\n    check! { slot, A }\n}\n", "check! { slot, A }\n", "check![slot, A];\n"):
            file.write_text(header + body)
            rejects(table.written, "check! must be a top-level declaration")
        for gate in ("# [cfg", "#\n[ cfg", "# ! [cfg"):
            file.write_text(header + gate + '(target_arch = "x86_64")]\ncheck!(slot, A);\n')
            assert set(table.written()) == {(check, "x86_64")}, gate
        for body in ('#[r#cfg(target_arch = "x86_64")]\ncheck!(slot, A);\n', '#![r#cfg(target_arch = "x86_64")]\ncheck!(slot, A);\n',
                     '#\u200e[cfg(target_arch = "x86_64")]\u200e\ncheck!(slot, A);\n', "mod a {\n    check\u200e! { slot, A }\n}\n"):
            file.write_text(header + body)
            rejects(table.written, "raw identifier or non-ASCII code")
        file.write_text(header + '// r# \u200e\ncheck!(slot, "\u200e");\n')
        assert len(table.written()) == 2
        file.write_text(header + '#[doc = "a"] #[cfg_attr(all(), cfg([x]))]\ncheck!(slot, A);\n')
        rejects(table.written, "unit/slot: ")
print("duplicate assignments rejected; renaming one CPU's check leaves the other alone")
