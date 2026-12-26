#!/usr/bin/env python3
"""List how much of every public AArch64 function is proven.

The table joins three sources: the symbols of the built objects, the reports
of verify.py and the Rust source. The categories are

  proven    the public function is itself verified code with a contract
  checked   verification/bounded.py compares it as a whole with the statement
            of musl for all arguments (stated beside each harness)
  compared  tests/aarch64/every runs it and musl on all 2^32 arguments
  partial   it is ordinary Rust that calls verified functions of its unit,
            directly or through others; the rest of it is only tested
  unproven  none of these, or its unit is not verified on this target

The first that fits counts; the columns show the verified functions in any case.
A contract covers what it says and no more, so `proven` is no claim that the
function follows the C standard. Calls are found by name in the source of the
unit; calls into other units and from assembly are not followed. The last columns give the
contracts that take part and the trusted bodies among them.
"""
import argparse
import collections
import json
import pathlib
import re
import subprocess
import sys

sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import build  # noqa: E402
sys.path.insert(0, str(build.ROOT / "verification"))
import bounded  # noqa: E402

DECLARATION = re.compile(r"(?P<attributes>(?:#\[[^\n]*\]\s*)*)"
                         r"(?P<before>(?:pub(?:\([a-z ]+\))?\s+|open\s+|closed\s+|uninterp\s+|const\s+|unsafe\s+"
                         r"|broadcast\s+|extern\s+\"C\"\s+|spec\s+|proof\s+)*)fn\s+(?P<name>\w+)")
# A call or a method call.
CALL = re.compile(r"(?<![.\w])([A-Za-z_]\w*)\s*(?:::<[^>()]*>\s*)?\(|\.([A-Za-z_]\w*)\(")
MODULE = re.compile(r"(?:#\[path\s*=\s*\"([^\"]+)\"\]\s*)?(?:pub(?:\([a-z ]+\))?\s+)?mod\s+(\w+)\s*;")


def closing(text, at):
    depth = 0
    for i in range(at, len(text)):
        depth += (text[i] == "{") - (text[i] == "}")
        if depth == 0:
            return i
    return len(text)


def files(path):
    """The files of a crate, following its modules."""
    todo, seen = [(path, path.parent)], {}
    while todo:
        path, home = todo.pop()
        # A harness is no part of the object.
        if path in seen or not path.exists() or build.ROOT / "verification" in path.parents:
            continue
        text = path.read_text()
        seen[path] = text
        for at, name in MODULE.findall(text):
            for candidate in ([path.parent / at] if at else [home / f"{name}.rs", home / name / "mod.rs"]):
                todo.append((candidate.resolve(), candidate.parent if at else home / name if candidate.stem == "mod" else home))
    return seen


def functions(source):
    """Executable functions by name: (verified, trusted, names it uses)."""
    table = {}
    for path, text in files(source).items():
        text = re.sub(r'"(?:[^"\\\n]|\\.)*"', lambda m: '"C"' if m[0] == '"C"' else '""', re.sub(r"//[^\n]*", "", text))
        text = re.sub(r"'(?:[{}\"]|\\.)'", "' '", text)
        ghost = []
        for m in re.finditer(r"verus!\s*\{", text):
            ghost.append((m.start(), closing(text, m.end() - 1)))
        found = list(DECLARATION.finditer(text))
        for m, after in zip(found, [*found[1:], None]):
            if re.search(r"\b(spec|proof)\b", m["before"]):
                continue
            body = text[m.end():after.start() if after else len(text)]
            verified = any(a < m.start() < b for a, b in ghost)
            trusted = "external_body" in m["attributes"] or "verifier::external" in m["attributes"]
            old = table.get(m["name"], (True, False, set()))
            # Two functions of one name count as verified only if both are.
            calls = {a or b for a, b in CALL.findall(body)}
            table[m["name"]] = (old[0] and verified and not trusted, old[1] or trusted,
                                old[2] | calls)
    return table


def compared():
    """The functions of every.c, which has tables of them."""
    text = (build.ROOT / "tests/aarch64/every/every.c").read_text().replace("\\\n", " ")
    # These two take four bytes there, which is not every string.
    return {name for row in re.findall(r"^#define (?:ONE|WHOLE|MORE|CHARACTER|LOCALE)\(X\) (.*)$", text, re.M)
            for name in re.findall(r"X\((\w+)\)", row)} - {"mbrtowc", "mbstowcs"}


def exports(target):
    """Public functions of an object and the symbols at the same place."""
    places = collections.defaultdict(list)
    out = subprocess.run(["readelf", "-sW", target], check=True, capture_output=True, text=True).stdout
    public = []
    for line in out.splitlines():
        f = line.split()
        if len(f) == 8 and f[6].isdigit() and f[4] in ("GLOBAL", "WEAK") and f[3] in ("FUNC", "NOTYPE"):
            places[f[6], f[1]].append(f[7])
            if f[5] == "DEFAULT" and not f[7].startswith("_R"):
                public.append((f[7], (f[6], f[1])))
    return [(name, places[place]) for name, place in sorted(public)]


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--objects", type=pathlib.Path, required=True)
    parser.add_argument("--verify", type=pathlib.Path, required=True, help="verify.json of verify.py")
    parser.add_argument("--out", type=pathlib.Path, required=True)
    args = parser.parse_args()
    report = json.loads(args.verify.read_text())["units"]
    rows, count, everywhere = [], collections.Counter(), compared()
    for unit, source, *_ in build.units(None):
        target = args.objects / f"{unit}.o"
        if not target.exists():
            continue
        state = report.get(unit, {}).get("state", "unproven")
        table = functions(build.ROOT / source)
        public = exports(target)
        same = {name: next((n for n in places if n in table), None) for name, places in public}
        for name, places in public:
            own = next((n for n in [name, *places] if n in table), None)
            category, helpers, trusted = "unproven", set(), set()
            if own and state == "verified":
                seen, todo = set(), [own]
                while todo:
                    now = todo.pop()
                    if now in seen:
                        continue
                    seen.add(now)
                    verified, external, uses = table[now]
                    if verified:
                        helpers.add(now)
                    if external:
                        trusted.add(now)
                    todo.extend(u if u in table else same.get(u) for u in uses if u in table or same.get(u))
                category = "proven" if table[own][0] else "partial" if helpers else "unproven"
            if category != "proven":
                names = {name, *places}
                category = "checked" if names & bounded.whole(pathlib.Path(source).parts[1].removeprefix("velc-")) else "compared" if names & everywhere else category
            count[category] += 1
            rows.append((unit, name, category, " ".join(sorted(helpers - {own})), " ".join(sorted(trusted))))
    with args.out.open("w") as f:
        f.write("unit\tfunction\tcategory\tverified functions it uses\ttrusted bodies it uses\n")
        f.writelines("\t".join(r) + "\n" for r in rows)
    print(len(rows), dict(count))


if __name__ == "__main__":
    main()
