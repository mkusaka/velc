#!/usr/bin/env python3
"""Compare the crates with the shipped sources: moving must be the only change.

Every item (function, type, implementation, constant) is reduced to its text without
visibility, without the marks of a C entry and without comments and white space. The
two lists have to agree but for imports, module declarations and what is printed.
"""
import collections
import pathlib
import re
import sys

sys.dont_write_bytecode = True
HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from items import items

UNITS = ("arch", "lock", "cancel", "tsd", "wait", "thread", "thread_sync_extra")


def plain(text):
    text = re.sub(r"//[^\n]*", "", text)
    text = re.sub(r"#\[verifier::assume_unsupported_attributes\]|#\[unsafe\((no_mangle|link_section = \"[^\"]*\")\)\]|#\[macro_export\]", "", text)
    # Ghost functions that other crates see are inline, so that Verus makes no object code for them.
    text = re.sub(r"#\[inline\(always\)\]\s*(?=(pub\s*(\((crate|super)\))?\s*)?((open|closed)(\((crate|super)\))? |uninterp |broadcast |tracked )*(spec|proof|axiom)\b)", "", text)
    text = re.sub(r"\bpub\s*(\((crate|super)\))?|\bextern \"C\"(?= fn \w+\s*[(<])", "", text)
    text = re.sub(r"\bopen\s*(\((crate|super)\))?\s*(?=spec\b)", "", text)
    return re.sub(r"\s+", "", text)


def load(files):
    found = collections.defaultdict(list)
    for path in files:
        for text, _, kind, name in items(path.read_text()):
            if kind not in ("use", "mod", "inner"):
                found[plain(text)].append((path.relative_to(HERE.parent), kind, name))
    return found


old = load(sorted(p for u in UNITS for p in (HERE.parent / f"crates/velc-{u}/src").rglob("*.rs")))
new = load(sorted(p for p in (HERE / "crates").rglob("*.rs") if "velc-entry" not in p.parts))
same = sum(len(v) for k, v in old.items() if k in new)
print(sum(map(len, old.values())), "items before,", same, "of them unchanged")
for title, a, b in (("only before", old, new), ("only after", new, old)):
    for text, places in a.items():
        for place in places[len(b.get(text, ())):]:
            print(f"  {title}: {place[0]} {place[1]} {place[2]}: {text[:110]}")
for word in ("external_body", "assume(", "admit(", "assume_specification", "external_fn_specification", "uninterp"):
    counts = [sum(t.count(word) * len(p) for t, p in side.items()) for side in (old, new)]
    print(f"{word}: {counts[0]} before, {counts[1]} after")
