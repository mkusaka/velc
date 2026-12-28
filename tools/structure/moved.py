#!/usr/bin/env python3
"""What a commit that moves code changed besides the place.

usage: moved.py source REVISION              every item of crates/ that is not as in REVISION, and what differs
       moved.py objects BEFORE AFTER [UNIT...]    the functions that differ between the unit objects of two directories

An item is a function, a type, an implementation, a constant or a use of a macro at the top of a file. One
that says the same in another file has moved; one that differs in marks only (visibility, #[inline],
documentation) is listed with these marks; everything else is new, gone or changed, and needs a reason in the
review. The trusted places are counted on both sides.

An object can differ although no function does, for instance by the name of a private symbol. For each
function that differs, its size and what it refers to are compared, so that a call where the code was inlined
is seen.
"""
import collections
import pathlib
import re
import subprocess
import sys

sys.dont_write_bytecode = True
ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))
TRUST = ("external_body", "assume(", "admit(", "assume_specification", "external_fn_specification", "external_type_specification",
         "uninterp ", "assume_new", "unsafe ", "asm!")
VISIBLE = r"\bpub\b\s*(?:\((?:crate|super|in [\w:]+)\))?"
MARK = re.compile(rf"{VISIBLE}|\b(?:open|closed)\b\s*(?:\((?:crate|super)\))?(?=\s*(?:broadcast\s+)?(?:spec|proof)\b)|#\[inline(?:\(\w+\))?\]|"
                  r"#\[(?:cfg_attr\([^\]]*, )?allow\([^\]]*\)\)?\]|#\[verifier::assume_unsupported_attributes\]")


def skip(text, at):
    """The end of a comment, a string or a character that starts here, or None."""
    if text.startswith("//", at):
        end = text.find("\n", at)
        return len(text) if end < 0 else end
    if text.startswith("/*", at):
        return text.index("*/", at) + 2
    raw = re.compile(r'(?:b|c)?r(#*)"').match(text, at)
    if raw and (at == 0 or not (text[at - 1].isalnum() or text[at - 1] == "_")):
        return text.index('"' + raw[1], raw.end()) + 1 + len(raw[1])
    if text[at] == '"':
        end = at + 1
        while text[end] != '"':
            end += 2 if text[end] == "\\" else 1
        return end + 1
    if text[at] == "'" and (one := re.compile(r"'(?:\\.[^']*|[^\\'])'").match(text, at)):
        return one.end()
    return None


def close(text, at):
    """The end of the bracket that opens here."""
    depth = 0
    while True:
        if past := skip(text, at):
            at = past
            continue
        depth += (text[at] in "([{") - (text[at] in ")]}")
        at += 1
        if depth == 0:
            return at


def ending(text, head, whole):
    """The end of an item without a macro: a `;`, or the block that is its body and not a part of its contract."""
    at, function = head, re.search(r"\bfn\b", text[head:text.find("{", head)] if "{" in text[head:] else text[head:])
    while True:
        if past := skip(text, at):
            at = past
        elif text[at] in "([":
            at = close(text, at)
        elif text[at] == "{":
            contract = re.search(r"\bensures\b", text[head:at])
            at = close(text, at)
            if whole and not contract:
                continue
            after = text[at:].lstrip()
            # A block in a contract goes on with an operator or a comma, or the body follows it.
            if not (function and after and (after[0] in ",&|=<>+-.*){" or re.match(r"(?:else|requires|ensures|returns|decreases|recommends|opens_invariants|no_unwind)\b", after))):
                return at
        else:
            at += 1
            if text[at - 1] == ";":
                return at


def items(text):
    """[(text, kind, name)] of a file. The blocks `verus! { }` are opened."""
    found, at = [], 0
    while at < len(text):
        start = at
        while at < len(text):  # Space, comments and attributes belong to the next item.
            if text[at].isspace():
                at += 1
            elif text.startswith(("//", "/*"), at):
                at = skip(text, at)
            elif mark := re.compile(r"#(!?)\[").match(text, at):
                at = close(text, mark.end() - 1)
                if mark[1]:
                    found.append((text[start:at], "inner", ""))
                    start = at
            else:
                break
        if at >= len(text):
            break
        if opened := re.compile(r"(?:::vstd::prelude::)?verus!\s*\{").match(text, at):
            end = close(text, opened.end() - 1)
            found += items(text[opened.end():end - 1])
            at = end
            continue
        here = lambda pattern: re.compile(pattern).match(text, at)
        front = rf"(?:{VISIBLE}\s+)?"
        use = here(rf"{front}(?:broadcast\s+)?use\b")
        value = here(rf"{front}(?:exec\s+|closed\s+|open\s+|spec\s+)*(?:const(?!\s+(?:unsafe\s+)?(?:extern[^{{(]*)?fn\b)|static|type)\b")
        macro = here(r"(?:\w+::)*\w+!\s*(?:\w+\s*)?[({\[]")
        head = at
        if macro:
            at = close(text, macro.end() - 1)
            at += text[at:at + 1] == ";"
        else:
            at = ending(text, at, bool(use or value))
        whole = text[head:at]
        named = re.search(r"\b(fn|struct|enum|union|trait|mod|const|static mut|static|type|layout|size_of)\s+(\w+)", whole)
        if re.match(r"(?:unsafe )?impl\b", whole):
            kind, name = "impl", re.sub(r"\s+", " ", whole.split("{")[0])[:90].strip()
        elif use:
            kind, name = "use", re.sub(r"\s+", " ", whole)[:90]
        elif macro:
            kind, name = "macro", re.match(r"(?:\w+::)*(\w+!\s*\w*)", whole)[1]
        elif re.match(r'(?:unsafe\s+)?extern\s+"C"\s*\{', whole):
            kind, name = "extern", ""
        elif named:
            kind, name = named[1], named[2]
        else:
            kind, name = "?", whole[:40]
        found.append((text[start:at], kind, name))
    return found


def bare(text, marks=False):
    """The item without comments and space, and without the marks if they do not count."""
    out, at = [], 0
    while at < len(text):
        end = skip(text, at)
        if end and text.startswith(("//", "/*"), at):
            out.append(" ")
        elif end:
            out.append(text[at:end])
        else:
            end = at + 1
            out.append(text[at])
        at = end
    text = "".join(out)
    if not marks:
        text = MARK.sub("", text)
    return re.sub(r"\s+", " ", re.sub(r"\s*([^\w\s])\s*", r"\1", text)).strip()


def marks(text):
    return collections.Counter(re.sub(r"\s+", "", m) for m in MARK.findall(bare(text, marks=True)))


def compare(before, after):
    """{file: text} on both sides. The lines to print."""
    sides = [collections.defaultdict(list), collections.defaultdict(list)]
    for side, files in zip(sides, (before, after)):
        for path, text in files.items():
            for whole, kind, name in items(text):
                side[bare(whole)].append((path, kind, name, whole))
    lines, counts = collections.defaultdict(list), collections.Counter()
    for key in {**sides[0], **sides[1]}:
        old, new = list(sides[0].get(key, ())), list(sides[1].get(key, ()))
        # First the ones that are the same in the same place, then in the same file, then anywhere.
        for same in (lambda a, b: a == b, lambda a, b: a[0] == b[0], lambda a, b: a[1] not in ("use", "mod")):
            for a in list(old):
                if (b := next((b for b in new if same(a, b)), None)) is None:
                    continue
                old.remove(a)
                new.remove(b)
                counts["unchanged" if a == b or a[0] == b[0] and marks(a[3]) == marks(b[3]) else "moved or marked"] += 1
                notes = []
                if a[0] != b[0]:
                    notes.append(f"from {a[0]}")
                gone, come = marks(a[3]) - marks(b[3]), marks(b[3]) - marks(a[3])
                if gone or come:
                    notes.append(f"marks {' '.join(gone.elements()) or 'none'} => {' '.join(come.elements()) or 'none'}")
                if notes:
                    lines[b[0]].append(f"  {b[1]} {b[2]}: {', '.join(notes)}")
        for title, left in (("gone", old), ("new", new)):
            for path, kind, name, whole in left:
                counts[title] += 1
                lines[path].append(f"  {title}: {name if kind == 'use' else f'{kind} {name}'}: {bare(whole, marks=True)[:160]}")
    out = [line for path in sorted(lines) for line in (path, *sorted(lines[path]))]
    out.append("items: " + ", ".join(f"{n} {what}" for what, n in sorted(counts.items())))
    for word in TRUST:
        numbers = [sum(key.count(word) * len(places) for key, places in side.items()) for side in sides]
        out.append(f"{word.strip()}: {numbers[0]} before, {numbers[1]} after")
    return out


def source(revision):
    def git(*line):
        return subprocess.run(["git", *line], cwd=ROOT, check=True, text=True, capture_output=True).stdout
    changed = [p for p in git("diff", "--name-only", "--no-renames", revision, "--", "crates").splitlines() if p.endswith(".rs")]
    there = set(git("ls-tree", "-r", "--name-only", revision, "--", "crates").splitlines())
    before = {p: git("show", f"{revision}:{p}") for p in changed if p in there}
    after = {p: (ROOT / p).read_text() for p in changed if (ROOT / p).exists()}
    print("\n".join(compare(before, after)))


def functions(path):
    """{(section, name): [content, what it refers to]} of an object."""
    import split_unit
    made, found = split_unit.Object(path.read_bytes()), {}
    for at in made.content():
        section = made.sections[at]
        name = next((s.name for s in made.symbols if s.shndx == at and s.name and s.name[0] != "$"), section.name)
        relas = [(r.offset, r.type, r.addend, made.symbols[r.symbol].name or made.sections[made.symbols[r.symbol].shndx].name) for r in made.relas[at]]
        found.setdefault((re.match(r"\.?\w*", section.name)[0], name), []).append((section.data, section.size, relas))
    return found


def objects(before, after, only):
    names = sorted({p.name for d in (before, after) for p in d.glob("*.o")})
    names = [n for n in names if not only or n.removesuffix(".o") in only]
    same = 0
    for name in names:
        a, b = before / name, after / name
        if not a.exists() or not b.exists():
            print(f"{name}: only {'after' if b.exists() else 'before'}")
            continue
        if a.read_bytes() == b.read_bytes():
            same += 1
            continue
        old, new = functions(a), functions(b)
        differ = [k for k in sorted({*old, *new}) if old.get(k) != new.get(k)]
        sizes = [sum(size for parts in side.values() for _, size, _ in parts) for side in (old, new)]
        print(f"{name}: differs, {sizes[0]} => {sizes[1]} bytes" + ("" if differ else "; no function and no data does"))
        for key in differ:
            size = [sum(s for _, s, _ in side.get(key, ())) for side in (old, new)]
            refers = [collections.Counter(r[3] for *_, relas in side.get(key, ()) for r in relas) for side in (old, new)]
            print(f"  {key[1]}: {size[0]} => {size[1]} bytes; refers no more to {sorted((refers[0] - refers[1]).elements())}, now to {sorted((refers[1] - refers[0]).elements())}")
    print(f"{same} of {len(names)} objects are the same")


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "source":
        source(sys.argv[2])
    elif len(sys.argv) >= 4 and sys.argv[1] == "objects":
        objects(pathlib.Path(sys.argv[2]), pathlib.Path(sys.argv[3]), sys.argv[4:])
    else:
        raise SystemExit(__doc__)
