#!/usr/bin/env python3
"""Say of every public function, for each target, what is proven of it.

usage: proof_map.py            write docs/porting/proof-map.tsv and proof-summary.md
       proof_map.py --check    fail if it is out of date
       proof_map.py --test     show that wrong inputs change the verdicts

There are three questions, each with a verdict of its own. It says who gave the
proof: `proven by Verus`, `checked completely by Kani`, or `by form`, which is
no proof. Otherwise it is `checked within limits by Kani`, `partly` or `not proven`, with what is
missing, or `not applicable`, with the reason.

  safety       Everything that the function may call is code that Verus proves, or
               a trusted place whose judgement in the ledger names an assumption
               of docs/assumptions.md. Ordinary Rust is missing here even where it has
               no `unsafe`: nobody checks there what a contract asks for.
  result       Verus proves a contract that states the whole result (WHOLE). Or Kani
               compares the function with the statement of musl, on AArch64 only: completely, or
               within limits that the verdict names; bounded.py tells which. Its harnesses
               replace the instructions of assembly, and the functions that they stub.
  termination  Verus proves it if all code that the function reaches is verified, so that
               every loop and recursion has a measure. `By form` is ordinary Rust or
               assembly without a loop, a circle of calls, a function of the program or a system
               call. If verified functions with loops take part, it says so: their measure
               holds if the code that calls them keeps the contract, which nobody checks.
               That a system call or a function of the program returns is nowhere
               assumed, so a function that has one is `partly` at best.

Kani gives nothing to safety and termination here.

`partly` means that some verified function takes part. Tests, also those on
every argument, property tests and fuzzing count for nothing here.

The calls come from the source by name, too many rather than too few, and
between units by symbol. A method whose receiver is unclear counts for every
plausible type in scope. A circle means a path back to the same function in
this conservative graph, not necessarily recursion at run time.
Where nothing is found that could go on for ever, the instructions of the objects must have no
system call and no call of a pointer either. What a symbol is comes from docs/porting/entries.tsv,
which entries.py makes from the built libraries. That the proofs pass is the
result of verify.py and build.sh, not of this script.
"""
import collections
import csv
import functools
import json
import pathlib
import posixpath
import re
import sys

sys.dont_write_bytecode = True
ROOT = pathlib.Path(__file__).resolve().parents[1]
sys.path[:0] = [str(ROOT / "tools/ledger"), str(ROOT / "verification")]
import bounded  # noqa: E402
import contracts  # noqa: E402
import ledger  # noqa: E402

TABLE = "docs/porting/proof-map.tsv"
SUMMARY = "docs/porting/proof-summary.md"
ENTRIES = "docs/porting/entries.tsv"
ASSUMPTIONS = "docs/assumptions.md"
COLUMNS = ("function", "arch", "unit", "safety", "result", "termination", "assumptions")
PROVEN, COMPLETE, FORM = "proven by Verus", "checked completely by Kani", "by form"
LIMITS, PARTLY, NOT, NONE = "checked within limits by Kani", "partly", "not proven", "not applicable"
VERDICTS = (PROVEN, COMPLETE, FORM, LIMITS, PARTLY, NOT, NONE)
ENTRY, OTHER, TRUST, CODE = "the entry is ordinary Rust", "ordinary Rust", "trusted without a named assumption", "assembly of"
# Functions whose contract was read and found to state everything that C says of the
# result. The script only checks that the function is verified and has an `ensures`.
WHOLE = set("""
isalnum isalpha isascii isblank iscntrl isdigit isgraph islower isprint ispunct isspace isupper isxdigit
tolower toupper toascii
__isalnum_l __isalpha_l __isblank_l __iscntrl_l __isdigit_l __isgraph_l __islower_l __isprint_l __ispunct_l
__isspace_l __isupper_l __isxdigit_l __tolower_l __toupper_l
abs labs llabs imaxabs div ldiv lldiv imaxdiv ffs ffsl ffsll
__libc_current_sigrtmin __libc_current_sigrtmax
htons ntohs htonl ntohl inet_makeaddr inet_lnaof inet_netof
ether_line ether_hostton ether_ntohost
__month_to_secs
gethostid lckpwdf ulckpwdf getspent
gethostent getnetent getnetbyaddr getnetbyname getservent res_init
getutent getutxent getutid getutxid getutline getutxline pututline pututxline
""".split())
ID = re.compile(r"\b[A-Z]\d+\b")
# No question of its own: the promise of a C caller is part of what is proven, and
# an attribute that Verus does not check changes no code.
PASSED = ("unsafe-fn", "unchecked-attribute", "no-decreases", "unsafe-extern")
CALLBACK = re.compile(r"callback|function of the (?:call|program)|function that the (?:call|program)|comparison function")
SYSTEM = re.compile(r"\b(?:svc|syscall)\b")
LOOP = re.compile(r"\b(?:loop|while)\b|\bfor\s+[^<]")
# A jump back to a local label, or a repeated string instruction; `v0.16b` is a register.
LIBRARIES = {"core", "alloc", "std", "vstd", "usize", "isize", "f32", "f64", "f128", "char", "str", "bool", "Self",
             *(f"{sign}{bits}" for sign in "ui" for bits in (8, 16, 32, 64, 128))}
# Words before a bracket that call nothing, also of proofs.
NO_CALLS = set("let in if for match return while loop by ghost tracked old final assert assume requires ensures".split())
AGAIN = re.compile(r"(?<![.\w])\d+b\b|\brep[a-z]*\b")


def plain(text):
    """Comments separate tokens, including the name and the opening bracket of a call."""
    # Do not join two quoted comment markers across an intervening call.
    return re.sub(r'"(?:[^"\\]|\\.)*"|//[^\n]*|/\*.*?\*/',
                  lambda m: m[0] if m[0].startswith('"') else " ", text, flags=re.S)


def named(texts, limit=3):
    texts = sorted(set(texts))
    return ", ".join(texts[:limit]) + (f" and {len(texts) - limit} more" if len(texts) > limit else "")


def places(text):
    """The numbers of the assumptions, and the functions that the document names as the place of each.

    It writes "`f`, `g` in `path`", "`path` (`f`, `g`)", or "sem (`f`)" with a name of its first table.
    """
    known, found, listed = set(), collections.defaultdict(set), "((?:`[^`]+`(?:, | and )?)+)"
    rows = [[c.strip() for c in line.strip("|").split("|")] for line in text.splitlines() if line.startswith("| ")]

    def paths(cell, home=""):
        """All paths of a cell; one without a directory is in that of the path before it, or of the first."""
        full, first = {}, re.search(r"`(crates/[\w./-]+?/src)\b", cell)
        home = first[1] if first else home
        for path in re.findall(r"`((?:crates/|velc-)?[\w./-]+(?:\.rs|/src))`", cell):
            if path.startswith("velc-"):
                path = "crates/" + path
            if path.startswith("crates/"):
                home = path if path.endswith("/src") else path.rpartition("/")[0]
            elif "/" not in path:
                full[path] = f"{home}/{path}"
                continue
            full[path] = full[path.removeprefix("crates/")] = path
        return full
    proofs = {r[0]: set(paths(r[2]).values()) for r in rows if len(r) == 3 and re.fullmatch("[a-z]+", r[0])}
    for number, _, where, *_ in (r for r in rows if len(r) > 2 and re.fullmatch(r"[A-Z]\d+", r[0])):
        known.add(number)
        proof = next((p for p in proofs if re.match(rf"{p}\b", where)), None)
        full = paths(where, next((re.sub(r"/[^/]*\.rs$", "", p) for p in sorted(proofs.get(proof, ())) if p.startswith("crates/")), ""))
        for names, path in re.findall(listed + r" in `([^`]+)`", where):
            found[number] |= {(n, full[path]) for n in re.findall(r"`([^`]+)`", names) if path in full}
        for path, names in re.findall(r"`([^`]+)` \(" + listed + r"\)", where):
            found[number] |= {(n, full[path]) for n in re.findall(r"`([^`]+)`", names) if path in full}
        for proof, names in re.findall(r"\b([a-z]+) \(" + listed, where):
            found[number] |= {(n, p) for n in re.findall(r"`([^`]+)`", names) for p in proofs.get(proof, ())}
    return known, found


def closed(text, at):
    """From the first bracket on, up to the one that closes it."""
    depth = 0
    for i in range(at, len(text)):
        depth += (text[i] in "{([") - (text[i] in "})]")
        if depth == 0 and text[i] in "})]":
            return text[at:i + 1]
    return text[at:]


ONLY = re.compile(r'#\[cfg\((not\()?target_arch\s*=\s*"(\w+)"\)?\)\]')


def on(text, arch):
    """The text of a function without the blocks and statements that are for another machine."""
    at = 0
    while m := ONLY.search(text, at):
        at = m.end()
        if (m[2] == arch) != bool(m[1]):
            continue
        depth = 0
        while at < len(text):
            c, at = text[at], at + 1
            depth += (c in "{([") - (c in "})]")
            if depth < 0:  # the last expression of a block
                at -= 1
                break
            if depth == 0 and c in ";,}":
                break
        text, at = text[:m.start()] + text[at:], m.start()
    return text


def asm_text(source, row):
    return closed("\n".join(source.splitlines()[row["line"] - 1:])[row["column"] - 1:], 0)


class Unit:
    """The functions of one unit on one target, and the calls among them."""

    def __init__(self, everything, name, arch):
        self.all, self.name, self.arch = everything, name, arch
        self.expansions = functools.cache(self.expansions)
        source = everything.source
        self.files = sorted(p for p in source.names.members[name] if arch in source.shipped(p).get(name, ()))
        by_name, self.made = source.index(self.files)

        def there(key):
            f = source.facts[key[0]]["functions"][key[1]]
            if f["ghost"]:
                return False
            found = [ledger.contexts((*way, *f["cfg"])) for unit, arches, way in source.ways[key[0]] if unit == name and arch in arches]
            # Without the build flags of a fixture or a probe.
            return any(context == "shipped" and () in on.get(arch, ()) for context, on in found)
        self.by_name = collections.defaultdict(list, {n: [k for k in keys if there(k)] for n, keys in by_name.items()})
        self.there = {k for keys in self.by_name.values() for k in keys}
        # What an operator or the end of a scope calls, and its type.
        self.hidden = [(k, re.findall(r"\w+", everything.function(k)["path"].rpartition("::")[0].split(" as ")[0])[-1:])
                       for keys in self.made.values() for k in keys if k in self.there and "$" not in everything.function(k)["name"]]
        self.hidden = [(k, kind[0]) for k, kind in self.hidden if kind]
        self.edges, self.guessed = {}, set()
        self.uncertain = set()
        self.modules = {}
        self.parents = collections.defaultdict(set)
        self.mounts = collections.defaultdict(set)
        self.namespaces = functools.cache(self.namespaces)
        self.structs = collections.defaultdict(set)
        self.forward = collections.defaultdict(set)
        self.ghost = set()
        self.imports = collections.defaultdict(lambda: collections.defaultdict(set))
        for p in self.files:
            file = pathlib.PurePath(p)
            module = file.parent.name if file.stem == "mod" else file.stem
            self.modules[p] = {module, *source.names.mounted[p]}
            for child, at, around, _ in source.facts[p]["modules"]:
                home = file.parent if at or file.stem in ("lib", "standalone", "mod") else file.with_suffix("")
                for relative in ([at] if at else [child + ".rs", child + "/mod.rs"]):
                    target = posixpath.normpath(home.joinpath(*around, relative))
                    self.parents[target].add(p)
                    self.mounts[target].add((p, (*around, child)))
            for at, _ in source.facts[p]["includes"]:
                target = posixpath.normpath(file.parent / at)
                self.mounts[target].add((p, ()))
                # The scanner has no enclosing scope for include! (it may even be a block).
                included = source.facts.get(target, {})
                if any(included.get(field) for field in ("functions", "imports", "modules", "macros")):
                    self.uncertain.add(f"include! in {p}")
            for name in re.findall(r"\bstruct\s+(\w+)", everything.plain[p]):
                self.structs[name].add(p)
            for f in source.facts[p]["functions"]:
                if f["ghost"]:
                    for home in self.modules[p] | {f["path"].rpartition("::")[0]}:
                        self.ghost.add((home, f["name"]))
            for alias, full in source.facts[p]["imports"]:
                # Both `use a::{self}` and `use a::{self as b}` import a module.
                full = full.removesuffix("::self")
                self.imports[p][full.split("::")[-1] if alias == "self" else alias].add(full)
                if file.stem == "mod" and "::" in full:
                    self.forward[module, alias].add(tuple(full.split("::")[-2:]))
        self.visible = functools.cache(self.visible)
        self.reachable_types = functools.cache(self.reachable_types)
        self.field_type = functools.cache(self.field_type)
        # A macro makes the name of a function: the words that its uses have in that place, or all of their words.
        self.macro = collections.defaultdict(set)
        for (path, i) in (k for n, keys in self.by_name.items() if "$" in n for k in keys):
            maker = source.facts[path]["functions"][i]["path"].split("!")[0].split("::")[-1]
            words = everything.passed(path, maker, source.facts[path]["functions"][i]["name"])
            for word in everything.given(path, maker) if words is None else words:
                self.macro[word].add((path, i))
        self.scopes = functools.cache(self.scopes)
        self.bind_imports()
        # `linked! { name }` declares a function of another unit.
        self.linked = {word for path in self.files for word in everything.given(path, "linked")}
        # Verified functions in a macro whose grammar the scanner does not know: their text up to the next one.
        self.unread = collections.defaultdict(str)
        for path in self.files:
            names = {f["name"] for f in source.facts[path]["functions"]}
            for text in (one for same in everything.macros[path].values() for one in same):
                if re.search(r"\bmod\s+", text) and set(re.findall(r"\bfn\s+(\w+)", text)) - names:
                    self.uncertain.add(f"macro module in {path}")
                if "verus!" in text:
                    for part in re.split(r"\bfn\s+(?=\w)", text)[1:]:
                        if (name := re.match(r"\w+", part)[0]) not in names:
                            self.unread[name] += part

    def owner(self, k):
        """The enclosing type or inline module, not a macro that makes a free function."""
        parent = self.all.function(k)["path"].rpartition("::")[0]
        return parent.split("::")[-1] if not parent.endswith("!") else ""

    def namespaces(self, path, seen=()):
        """All declaration paths of a file, including #[path] and inline parents."""
        if path in seen:
            return set()
        names = {prefix + suffix for parent, suffix in self.mounts[path]
                 for prefix in self.namespaces(parent, (*seen, path))}
        if names:
            return names
        # The ledger can include only part of a dependency's tree.
        file = pathlib.PurePath(path)
        root = (file.parts[1].replace("-", "_"), *file.parts[3:-1])
        return {root} if file.stem in ("lib", "standalone", "mod") else {(*root, file.stem)}

    def matching(self, key, parts, candidates):
        """Compare every path component, not just `common` in `a::common::f`."""
        parts = tuple(parts)
        if not parts:
            return set()
        wanted, roots = set(), set()
        for home in self.namespaces(key[0]):
            scope = home + tuple(self.all.function(key)["path"].split("::")[:-1])
            if self.owner(key)[:1].isupper() or " as " in self.owner(key):
                scope = scope[:-1]
            if parts[0] in ("crate", "self", "super"):
                if parts[0] == "crate":
                    scope = home[:1]
                at = 0
                while at < len(parts) and parts[at] in ("super", "self", "crate"):
                    if parts[at] == "super":
                        scope = scope[:-1]
                    at += 1
                wanted.add(scope + parts[at:])
            else:
                # Relative paths start here, imports can start at the crate
                # root, and dependencies name their own crate explicitly.
                wanted.add(scope + parts)
                roots.update((home[:1] + parts, parts))
        result, fallback = set(), set()
        for k in candidates:
            inline = tuple(self.all.function(k)["path"].split("::")[:-1])
            for home in self.namespaces(k[0]):
                full = home + inline
                if full in wanted:
                    result.add(k)
                elif full in roots:
                    fallback.add(k)
        return result or fallback

    def reachable_types(self, path):
        """Types a file can use without naming: returned values and their fields.

        For example, `ERROR.lock.hold()` needs the method of Lock even when
        only ERROR, not File or Lock, is imported. Follow type aliases too.
        """
        if not hasattr(self, "type_links"):
            self.type_links = collections.defaultdict(set)
            for p in self.files:
                for name, types in self.all.declarations(p):
                    self.type_links[name].update(types)
        text = self.all.plain[path]
        names = set(re.findall(r"\b[A-Z]\w*|(?<=::)\w+", text)) | set(self.imports[path])
        names.update(name for name, _ in self.all.declarations(path))
        todo = list(names & self.type_links.keys())
        while todo:
            for name in self.type_links.get(todo.pop(), ()):
                if name not in names:
                    names.add(name)
                    todo.append(name)
        return names

    def visible(self, p, q, owner):
        """A receiver may come through a module, a glob or an imported value, too."""
        if p == q or " as " in owner:
            return True
        text = self.all.plain[p]
        modules = self.modules[q] - {"lib", "standalone"}
        if any(re.search(rf"\b{re.escape(m)}\s*::", text) for m in modules):
            return True
        if owner in self.reachable_types(p):
            return True
        for paths in self.imports[p].values():
            for full in paths:
                if full.split("::")[0] in self.libraries:
                    continue
                parts = full.split("::")
                if modules.intersection(parts) or parts[-1] in (owner, "*"):
                    return True
        return False

    def field_type(self, p, owner, field):
        """A simple named field or the first field of a tuple struct."""
        text = self.all.plain[p]
        definition = re.search(rf"\bstruct\s+{re.escape(owner)}\b(?:\s*<[^;{{]*?>)?\s*([({{])", text)
        if not definition:
            return None
        fields = re.sub(r"\s*::\s*", "::", closed(text, definition.end() - 1)[1:-1])
        if definition[1] == "(":
            if field != "0":
                return None
            start = r"^\s*(?:pub(?:\([^)]*\))?\s+)?"
        else:
            start = rf"\b{field}\s*:\s*"
        match = re.search(start + r"(?:&\s*(?:'\w+\s*)?(?:mut\s+)?)?((?:\w+::)*\w+|\*)", fields)
        return match[1] if match else None

    def written_receiver(self, key, receiver):
        """Only self, its own field, or a parameter used solely for reads."""
        name, dot, field = receiver.partition(".")
        if name == "self":
            owner = self.owner(key)
            if not dot:
                return {owner}
            p = key[0]
            if self.structs[owner] == {p} and len(re.findall(rf"\bstruct\s+{re.escape(owner)}\b", self.all.plain[p])) == 1:
                kind = self.field_type(p, owner, field)
                if kind:
                    return {kind}
            return set()
        if dot:
            return set()
        text = self.all.body(key)
        header = re.search(r"\bfn\s+\w+[^({;]*\(", text)
        if not header:
            return set()
        params = closed(text, header.end() - 1)
        annotation = rf"[(,]\s*(?:mut\s+)?{name}\s*:(?!:)\s*(?:&\s*(?:'\w+\s*)?(?:mut\s+)?)?((?:\w+::)*\w+|\*)"
        # Nested fn types, patterns and attributes can declare unrelated
        # names. Never search inside them for a parameter of this function.
        if re.search(r"[(){}\[\]!]", params[1:-1]):
            return set()
        written = re.search(annotation, re.sub(r"\s*::\s*", "::", params))
        if not written:
            return set()
        # Whitelist reads rather than trying to enumerate Rust binding patterns.
        # Check the complete source (including contracts), not just active cfg.
        rest = text[header.end() - 1 + len(params):]
        word = rf"\b{name}\b"
        if len(re.findall(word, params)) != 1 or any(re.search(word, m) for m in self.expansions(key)):
            return set()
        for m in re.finditer(r"!\s*[({\[]|\b\w+\s*\{", rest):
            if re.search(word, closed(rest, m.end() - 1)):
                return set()
        if re.search(word + r"(?!\s*\.\s*\w+\s*(?:\(|::\s*<))", rest):
            return set()
        return {written[1]}

    def methods(self, key, short, text):
        """Only methods take a receiver. Narrow each occurrence separately."""
        p = key[0]
        candidates = [k for k in self.by_name[short] if self.all.function(k)["types"][:1] == ["self"]]
        if not candidates:
            return set()
        possible = {k for k in candidates if self.visible(p, k[0], self.owner(k))}
        result = set()
        # Rust permits whitespace around field separators. Never start a
        # receiver at the tail of a longer projection or qualified path.
        text = re.sub(r"\s*([.:])\s*", r"\1", text)
        # A turbofish already identifies the method; its types can contain
        # arbitrary nested delimiters, including tuples and function types.
        for m in re.finditer(rf"(?:(?<![.:\w])(\w+\.\w+|\w+))?\.{re.escape(short)}\s*(?:\(|::<)", text):
            kinds = self.written_receiver(key, m[1]) if m[1] else set()
            paths = {full for kind in kinds for full in self.imports[p].get(kind, {kind})}
            if paths and all(full.split("::")[0] in self.libraries - {"Self"} or full == "*" for full in paths):
                # A trait in scope can still extend an external type.
                result.update(k for k in possible if " as " in self.owner(k))
                continue
            kinds.update(full.split("::")[-1] for full in paths)
            typed = {k for k in candidates if self.owner(k) in kinds or
                     any(self.owner(k).startswith(f"<{kind} as ") for kind in kinds)}
            qualified = {k for full in paths for k in self.matching(key, full.split("::") if "::" in full else ("self", full), typed)}
            if m[1] == "self":
                qualified = {k for k in typed if k[0] == p and self.all.function(k)["path"].split("::")[:-1] ==
                             self.all.function(key)["path"].split("::")[:-1]}
            result |= qualified or typed or possible
        return result

    def scopes(self, key):
        parts = self.all.function(key)["path"].split("::")[:-1]
        if self.owner(key)[:1].isupper() or " as " in self.owner(key):
            parts = parts[:-1]
        return {home + tuple(n for n in parts if not n.endswith("!")) for home in self.namespaces(key[0])}

    def lookup(self, scope, parts, local=None):
        """Walk module bindings one component at a time, including aliases of modules."""
        head, *tail = parts
        if head == "crate":
            paths = {scope[:1]}
        elif head in ("self", "super"):
            paths = {scope if head == "self" else scope[:-1]}
        else:
            paths = set(self.bindings[scope].get(head, ()))
            if local:
                paths.update(self.bindings[local].get(head, ()))
            if (head,) in self.bindings:
                paths.add((head,))
        for name in tail:
            if name == "super":
                paths = {p[:-1] for p in paths}
            else:
                paths = {q for p in paths for q in self.bindings[p].get(name, ())}
        return paths

    def bind_imports(self):
        """Propagate finite sets of declaration paths until even cyclic re-exports settle."""
        self.bindings = collections.defaultdict(lambda: collections.defaultdict(set))
        self.items = collections.defaultdict(set)
        self.aliases = set()
        self.globs, self.local_globs = set(), set()
        self.macro_names = collections.defaultdict(set)
        uses = []

        def declare(full):
            for i in range(1, len(full)):
                self.bindings[full[:i]][full[i]].add(full[:i+1])

        for p in self.files:
            fact = self.all.source.facts[p]
            # A macro can manufacture a binding which never reaches the use visitor.
            # Its name can escape through reexports, so do not certify the unit.
            text = re.sub(r"\bbroadcast\s+use\b", " ", self.all.plain[p])
            if (len(re.findall(r"\buse(?=\s|::|\{)", text)) != len(fact["import_scopes"]) or
                    any("__dollar_" in alias + full for alias, full in fact["imports"]) or
                    re.search(r"\bcfg_attr\s*\([^]]*\bpath\s*=|\b(?:fn|mod)\s+r#", text)):
                self.uncertain.add(f"imports in {p}")
            for home in self.namespaces(p):
                declare(home)
                start = 0
                for end, modules, index in fact["import_scopes"]:
                    scope = home + tuple(modules)
                    declare(scope)
                    local = None if index is None else (p, index)
                    for alias, full in fact["imports"][start:end]:
                        alias = alias.removeprefix("r#")
                        parts = full.replace("r#", "").removesuffix("::self").split("::")
                        # Even a library name can be bound locally, possibly on a later pass.
                        uses.append((scope, local, parts[-1] if alias == "self" else alias, parts))
                        if alias == "*":
                            self.globs.add(local or scope)
                        elif alias != parts[-1]:
                            self.macro_names[alias].add(parts[-1])
                    start = end
        for name, keys in (*self.by_name.items(), *self.macro.items()):
            for key in keys:
                path = self.all.function(key)["path"].split("::")[:-1]
                for home in self.namespaces(key[0]):
                    full = home + tuple(n for n in path if not n.endswith("!")) + (name,)
                    self.items[full].add(key)
                    declare(full)
        changed = True
        while changed:
            changed = False
            for scope, local, alias, parts in uses:
                dest = self.bindings[local or scope]
                if alias == "*":
                    modules = self.lookup(scope, parts[:-1], local)
                    if modules or parts[0] not in LIBRARIES:
                        self.local_globs.add(local or scope)
                    additions = ((n, targets) for m in modules for n, targets in self.bindings[m].items())
                else:
                    additions = [(alias, self.lookup(scope, parts, local))]
                for name, targets in additions:
                    if targets and not targets <= dest[name]:
                        dest[name].update(targets)
                        self.aliases.add(name)
                        changed = True
        # Do not discard methods or qualified calls on a shadowed library either.
        self.libraries = LIBRARIES - {name for scope in self.bindings.values() for name in scope}

    def inherited(self, p, parts, seen=()):
        """Follow the parent's imports in `super::alias::f` and `use super::*`."""
        if p in seen:
            return {parts}
        explicit = parts[0] == "super" and len(parts) > 1
        if not explicit and "super::*" not in self.imports[p].get("*", ()):
            return {parts}
        head, *tail = parts[1:] if explicit else parts
        found = set()
        for parent in self.parents[p]:
            for full in self.imports[parent].get(head, ()):
                found |= self.inherited(parent, (*full.split("::"), *tail), (*seen, p))
            if any(k[0] == parent for k in self.by_name.get(head, ())):
                found.add(parts)
        return found or {parts}

    def resolve(self, key, word, called=False):
        """An import may add candidates even when a local or generated name matches."""
        parts = word.split("::")
        found = self.direct(key, word)
        if not found and called:
            found.update(self.macro.get(word, ()))
        for scope in self.scopes(key):
            for path in self.lookup(scope, parts, key):
                for k in self.items.get(path, ()):
                    # Local macro arguments include operands too. An imported item can
                    # be invoked through a value or parentheses, not just `name()`.
                    if "$" in self.all.function(k)["name"] and path == scope + (word,):
                        continue
                    found.add(k)
        if not found and called and len(parts) == 1 and (key in self.globs or self.scopes(key) & self.globs):
            # A missed module binding must not hide an inline child of this file.
            found.update(k for k in self.by_name[word] if k[0] == key[0] and self.all.function(k)["types"][:1] != ["self"])
        return found

    def direct(self, key, word):
        """Keep the qualifier. A module's free function is not an impl in its file."""
        p = key[0]
        source = self.all.source
        module, _, short = word.rpartition("::")
        if not module:
            local = {self.all.function(key)["name"], self.owner(key)}
            paths = self.imports[p].get(short, ())
            # A definition inside an inline module hides names in the file's
            # outer scope. Keep the full module chain, including inside impls.
            inline = self.matching(key, ("self",), (k for k in self.by_name[short]
                                   if k[0] == p and self.owner(k)[:1].islower() and "!" not in self.all.function(k)["path"]))
            if inline and not paths:
                return inline
            # Imports in the ledger include both targets. A local definition
            # on one target can replace an import on the other.
            nearby = inline or {k for k in self.by_name[short] if k[0] == p and (not self.owner(k) or
                                self.owner(k) in local and self.owner(k)[:1].islower())}
            if paths and all("::" in full for full in paths):
                return nearby.union(*(self.direct(key, "::".join(parts)) for full in paths
                                      for parts in self.inherited(p, tuple(full.split("::")))))
            # The ledger can see a mounted file whose complete module path is missing.
            if key in self.local_globs or self.scopes(key) & self.local_globs:
                nearby.update(k for k in source.meant(self.by_name, p, word) if k[0] != p and not self.owner(k))
            return nearby
        root, *rest = module.split("::")
        prefixes = self.imports[p].get(root, {root})
        paths = {parts for full in prefixes for parts in self.inherited(p, (*full.split("::"), *rest))
                 if parts[0] not in self.libraries - {"Self"}}
        if not paths:
            return set()
        found = set()
        for parts in paths:
            home = parts[-1]
            if home == "Self":
                parent = self.all.function(key)["path"].rpartition("::")[0]
                found.update(k for k in self.by_name[short] if k[0] == p and self.all.function(k)["path"] == f"{parent}::{short}")
                continue
            # A repeated module leaf is not an identity. Look in the current
            # scope for an unimported type or module. Keep implementations
            # when the direct item is a trait declaration.
            scope = parts if len(parts) > 1 or home in ("self", "super", "crate") else ("self", home)
            direct = self.matching(key, scope, self.by_name[short])
            if direct:
                found.update(direct)
                found.update(k for k in self.by_name[short] if self.owner(k).endswith(f" as {home}>"))
                continue
            found.update(k for k in self.macro.get(short, ()) if home in self.modules[k[0]])
            ways = [(home, short), *self.forward[home, short]]
            for mod, name in source.passed_on(ways):
                for k in self.by_name.get(name, ()):
                    q = k[0]
                    owner = self.owner(k)
                    if owner:
                        if owner.startswith("$"):
                            maker = self.all.function(k)["path"].partition("!")[0]
                            if mod in self.all.given(q, maker):
                                found.add(k)
                        elif owner == mod or owner.endswith(f" as {mod}>"):
                            found.add(k)
                    elif mod in self.modules[q] or mod == "self" and q == p or mod in ("super", "crate") and k in source.meant(self.by_name, p, word):
                        found.add(k)
        if not found and all((parts[-1], short) in self.ghost or
                             parts[-1] in ("Seq", "Map") and "vstd::prelude::*" in self.imports[p].get("*", ()) for parts in paths):
            return set()
        if not found and self.by_name.get(short):
            # Generated modules and aliases the ledger cannot expand. Keep all
            # candidates rather than silently losing a possible edge.
            self.guessed.add((p, word))
            return set(self.by_name[short])
        return found

    def calls(self, key):
        """Functions of the unit, and names of functions of others, that this function may call."""
        if key not in self.edges:
            source, (path, index) = self.all.source, key
            text = on(self.all.body(key), self.arch)
            # An operator, or the end of a scope, needs a value of its type, which somebody has to name.
            found = {k for k, kind in self.hidden if " as " in self.owner(k) and re.search(rf"\b{kind}\b", text)
                     and (k[0] == path or source.named(path, k[0], kind, text))}
            # The type in an operator's own signature does not call that operator.
            found.discard(key)
            macros = " ".join(self.expansions(key))
            used = self.all.used(key, macros, self.arch)
            given = set()
            whole = source.facts[path]["functions"][index]["path"]
            params = set(re.findall(r"\$\w+(?=\s*\()", self.all.body(key, whole=False))) if "!" in whole else set()
            # `$run(..)` is the function that the same use makes under this name,
            made = {n: k for n in params for k in self.by_name[n] if k[0] == path and self.all.function(k)["path"].split("!")[0] == whole.split("!")[0]}
            found.update(made.values())
            if params - set(made):
                # or any function that a use of the macro names.
                maker = whole.split("!")[0].split("::")[-1]
                places = [self.all.passed(path, maker, name) for name in params - set(made)]
                given = self.all.given(path, maker) if None in places else set().union(*places)
                used |= given
            for word in used:
                short = word.split("::")[-1]
                if word.startswith("."):
                    found.update(self.methods(key, word[1:], text + " " + macros))
                elif short in self.by_name or short in self.imports[path] or short in self.macro or short in self.aliases:
                    called = short in given or re.search(rf"(?<!\.)\b{re.escape(short)}\s*\(", text)
                    found.update(self.resolve(key, word, called))
            # A name without a source here is that of another unit, if it is declared so.
            far = {word for use in used for word in [use.split("::")[-1]]
                   if word in self.linked or word in given and (word, self.arch) in self.all.entries}
            self.edges[key] = [*sorted(found), *sorted(word for word in far if not source.meant(self.by_name, path, word))]
        return self.edges[key]

    def expansions(self, key):
        """What the macros of this unit that a function uses put there, and the functions that only a macro has."""
        todo, seen = [self.all.body(key)], {}
        while todo:
            text = todo.pop()
            for name in re.findall(r"(?<!\.)\b(\w+)\s*\(", text):
                if name in self.unread and name + "()" not in seen:
                    seen[name + "()"] = self.unread[name]
                    todo.append(self.unread[name])
            for name in re.findall(r"\b(\w+)\s*!\s*[({\[]", text):
                if name not in seen:
                    names, pending = set(), [name]
                    while pending:
                        alias = pending.pop()
                        names.add(alias)
                        pending.extend(self.macro_names[alias] - names)
                    seen[name] = "".join(one for p in self.files for n in sorted(names) for one in self.all.macros[p].get(n, ()))
                    todo.append(seen[name])
        return [text for text in seen.values() if text]

    def of_symbol(self, names):
        """The functions behind the symbols of one place."""
        found = []
        for name in names:
            *modules, short = name.split("::")
            keys = [k for k in self.by_name[short] if not self.all.function(k)["symbol"]]
            if modules:
                homes = lambda k: {pathlib.PurePath(k[0]).stem, *self.all.source.names.mounted[k[0]], *self.all.function(k)["path"].split("::")[:-1]}
                keys = [k for k in keys if len(modules) < 2 or modules[-1] in homes(k)] or keys
            else:
                keys = [k for k in [*keys, *self.macro.get(short, ())] if self.all.function(k)["exported"]]
            found += keys
        return sorted(set(found))


class Everything:
    def __init__(self, entries, whole=frozenset(WHOLE), changed=None, assumptions=None):
        self.source = contracts.Source(ledger, changed)
        # Keep caches local to this snapshot, including the altered inputs of --test.
        self.named = functools.cache(self.named)
        self.pointers = functools.cache(self.pointers)
        self.given = functools.cache(self.given)
        self.passed = functools.cache(self.passed)
        self.declarations = functools.cache(self.declarations)
        notes = (ROOT / ledger.NOTES).read_text()
        rows = ledger.ledger(self.source.facts, self.source.units, notes=notes)
        notes = notes.splitlines(keepends=True)
        # A changed function has no judgement.
        here = {(r["key"], r["_digest"]) for r in rows}
        ledger.annotate(rows, "".join(n for n in notes if not changed or not n.startswith(tuple(changed)) or tuple(n.split("\t")[:2]) in here))
        ledger.contracts(rows)
        self.rows = collections.defaultdict(list)
        for row in rows:
            if row["context"] == "shipped" and row["_function"]:
                self.rows[row["_function"]].append(row)
        self.known, self.places = places((ROOT / ASSUMPTIONS).read_text() if assumptions is None else assumptions)
        self.whole, self.units, self.bodies = whole, {}, {}
        self.macros, self.plain = {}, {}
        for path, text in self.source.text.items():
            self.plain[path] = text = plain(text)
            # The way that is taken is not known, so all ways of a macro count.
            self.macros[path] = collections.defaultdict(list)
            for m in re.finditer(r"macro_rules\s*!\s*(\w+)\s*[({\[]", text):
                self.macros[path][m[1]].append(closed(text, m.end() - 1))
        # A macro imported from a sibling file can make entries in its caller.
        self.macro_users = collections.defaultdict(set)
        for path, fact in self.source.facts.items():
            for name, _, _ in fact["uses"]:
                if name not in self.macros.get(path, {}):
                    self.macro_users[pathlib.PurePath(path).parent, name].add(path)
        self.entries = {(r["function"], r["arch"]): r for r in entries}
        self.left = {s: g["remaining"] for g in json.loads((ROOT / "verification/coverage.json").read_text()) for s in g["symbols"]}

    def declarations(self, path):
        """Overapproximate types exposed by values in one file, once for all units."""
        text = self.plain[path]
        items = [(f["name"], f["types"][-1]) for f in self.source.facts[path]["functions"] if not f["ghost"]]
        items += re.findall(r"\bstatic\s+(?:mut\s+)?(\w+)\s*:\s*([^=;]+)", text)
        items += re.findall(r"\btype\s+(\w+)[^;={]*=\s*([^;]+)", text)
        for m in re.finditer(r"\b(?:enum|struct)\s+(\w+)\b[^;{(]*[({]", text):
            items.append((m[1], closed(text, m.end() - 1)))
        return [(name, re.findall(r"\b[A-Z]\w*", types)) for name, types in items]

    def function(self, key):
        return self.source.facts[key[0]]["functions"][key[1]]

    def unit(self, name, arch):
        if (name, arch) not in self.units:
            self.units[name, arch] = Unit(self, name, arch)
        return self.units[name, arch]

    def body(self, key, whole=True):
        """The text of a function without comments, or of its block."""
        if (key, whole) not in self.bodies:
            row, column, first, left, last, right = self.function(key)["place"]
            lines = self.source.text[key[0]].splitlines()
            if first == 0:
                text = lines[row - 1][column:] if whole else ""
            else:
                row, column = (row, column) if whole else (first, left)
                part = [*lines[row - 1:last - 1], lines[last - 1][:right]]
                text = "\n".join([part[0][column:], *part[1:]])
            self.bodies[key, whole] = plain(text)
        return self.bodies[key, whole]

    def uses_text(self, path, macro):
        paths = {path}
        if macro in self.macros.get(path, {}):
            paths.update(self.macro_users[pathlib.PurePath(path).parent, macro])
        return "\n".join(self.plain[p] for p in sorted(paths))

    def given(self, path, macro):
        """The words in all uses of a macro in the file and its importing siblings."""
        text = self.uses_text(path, macro)
        return {w for m in re.finditer(rf"(?<!\w){re.escape(macro)}\s*!\s*[({{\[]", text) for w in re.findall(r"[A-Za-z_]\w*", closed(text, m.end() - 1))}

    def passed(self, path, macro, name):
        """The words that the uses of a macro in a file have in the place of one parameter, if its lists are simple."""
        def split(text, mark):
            parts, depth = [""], 0
            for c in text:
                depth += (c in "{([") - (c in "})]")
                if c == mark and depth == 0:
                    parts.append("")
                else:
                    parts[-1] += c
            return [p.strip() for p in parts if p.strip()]
        lists, found = [], set()
        for text in self.macros[path].get(macro, []):
            at = 1
            while m := re.compile(r"\s*;?\s*(?=\()").match(text, at):
                matcher = closed(text, m.end())
                body = re.compile(r"\s*=>\s*").match(text, m.end() + len(matcher))
                lists.append(matcher[1:-1].strip())
                at = body.end() + len(closed(text, body.end()))
        rows = []
        for matcher in lists:
            many = re.fullmatch(r"\$\((.*?);?\s*\)\s*;?\s*[*+]\s*(?:\$\(;\)\?)?", matcher, re.S)
            inner = split(many[1] if many else matcher, ",")
            if any(not re.fullmatch(r"\$\w+\s*:\s*\w+", part) for part in inner):
                return None
            rows.append((bool(many), [re.match(r"\$\w+", part)[0] for part in inner]))
        text = self.uses_text(path, macro)
        for m in re.finditer(rf"(?<!\w){re.escape(macro)}\s*!\s*[({{\[]", text):
            use = closed(text, m.end() - 1)[1:-1]
            fits = False
            for many, names in rows:
                parts = [split(row, ",") for row in (split(use, ";") if many else [use])]
                if all(len(row) == len(names) for row in parts):
                    fits = True
                    values = [row[names.index(name)] for row in parts] if name in names else []
                    if any("$" in v for v in values):
                        return None
                    found |= {w for v in values for w in re.findall(r"[A-Za-z_]\w*", v)}
            if not fits:
                return None
        return found if rows else None

    def used(self, key, more, arch):
        """The names that are called in a function, or stand where a value does: `f(`, `.f(`, `g(f)`, `[f, h]`."""
        def names(text):
            # The ledger's mentions include the signature and keep only the last
            # qualifier. Read paths at the actual use, including in macro bodies.
            text = re.sub(r"::<[^(){};]*?>::", "::", text.replace("r#", ""))
            text = re.sub(r"\s*::\s*", "::", text)
            text = re.sub(r"(?<!\.)\.\s+(?=\w)", ".", text)
            return set(re.findall(r"(?:\.|(?:\b\w+::)*)\b[A-Za-z_]\w*(?=\s*(?:[(,);\]}]|as\b|::<))", text))
        text = on(self.body(key, whole=False), arch)
        # A variable is no function: a name that is never called and that `let` introduces before any other use.
        own = {m[1] for m in re.finditer(r"\blet\s+(?:mut\s+)?(\w+)\b([^;]*)", text)
               if not re.search(rf"\b{m[1]}\b", text[:m.start()] + m[2]) and not re.search(rf"\b{m[1]}\s*(?:::|\()", text)}
        # Parameters and tuple bindings used as values are not function items.
        signature = self.body(key).partition("(")[2]
        for name in re.findall(r"(?:^|,)\s*(?:mut\s+)?(\w+)\s*:(?!:)", signature.partition(")")[0]):
            if not re.search(rf"\b{name}\s*\(", text):
                own.add(name)
        for m in re.finditer(r"\blet\s*\(([\w,\s]+)\)\s*=([^;]*);", text):
            for name in re.findall(r"\w+", m[1]):
                if not re.search(rf"\b{name}\b", text[:m.start()] + m[2]) and not re.search(rf"\b{name}\s*\(", text):
                    own.add(name)
        return names(text) - own | names(more)

    def start(self, symbol, arch, seen=()):
        """Functions, assembly on the way, and symbols without a source behind a symbol."""
        entry = self.entries.get((symbol, arch))
        if entry is None or symbol in seen:
            return set(), set(), {symbol} if entry is None else set()
        # The object of a crate has its name in Rust, the ledger that of its folder.
        name = entry["unit"]
        unit = self.unit(name.replace("_", "-") if name.startswith("velc_") else name, arch)
        keys = unit.of_symbol([symbol, *entry["names of the place"].split()])
        if keys:
            return {(unit, k) for k in keys}, set(), set()
        found, assembly, lost = set(), {symbol}, set()
        for name in entry["code names"].split():
            if name == "-":
                continue
            inside = unit.of_symbol([name])
            if inside:
                found |= {(unit, k) for k in inside}
            elif self.entries.get((name, arch), {}).get("kind") != "data" and ((name, arch) in self.entries or "::" in name):
                more = self.start(name, arch, (*seen, symbol)) if (name, arch) in self.entries else (set(), set(), {name})
                found, assembly, lost = found | more[0], assembly | more[1], lost | more[2]
        return found, assembly, lost

    def marks(self, symbol, arch):
        """The system calls and calls of pointers in the objects behind a symbol."""
        todo, seen, found = [symbol], set(), set()
        while todo:
            if (name := todo.pop()) not in seen:
                seen.add(name)
                names = self.entries.get((name, arch), {}).get("code names", "").split()
                found |= {n for n in names if n.startswith("!")}
                todo += [n for n in names if (n, arch) in self.entries]
        return found

    def closure(self, symbol, arch):
        """Everything that may run, and the calls among it."""
        found, assembly, lost = self.start(symbol, arch)
        own, todo, edges = set(found), list(found), {}
        while todo:
            node = todo.pop()
            if node in edges:
                continue
            unit, key = node
            lost.update(unit.uncertain)
            edges[node] = set()
            for other in unit.calls(key):
                if isinstance(other, str):
                    more = self.start(other, arch)
                    edges[node] |= more[0]
                    assembly, lost = assembly | more[1], lost | more[2]
                    continue
                f = self.function(other)
                if "$" in f["symbol"] or f["symbol"].startswith("__test_"):
                    continue
                if f["symbol"]:
                    more = self.start(f["symbol"], arch)
                    edges[node] |= more[0]
                    assembly, lost = assembly | more[1], lost | more[2]
                else:
                    edges[node].add((unit, other))
            todo += edges[node]
        return own, edges, assembly, lost

    def verified(self, key):
        f = self.function(key)
        return f["verus"] and not f["trusted"]

    def safety(self, nodes, arch):
        """Ordinary functions, trusted places without a named assumption, and the assumptions."""
        ordinary, bare, used = set(), set(), set()
        for _, key in nodes:
            f = self.function(key)
            if not f["verus"]:
                ordinary.add(f["path"])
            for row in self.rows[key]:
                if arch not in row["_arches"] or row["kind"] in PASSED or row["verus"] == ledger.PROVEN:
                    continue
                if self.registers(key, row):
                    continue
                names = {n for n in ID.findall(row["provable"] + " " + row["basis"]) if n in self.known} | self.named(key)
                used |= names
                if not names and f["verus"]:
                    bare.add(f["path"])
        return ordinary, bare, used

    def named(self, key):
        """The assumptions that name this function, or the type that it belongs to, as their place."""
        path = self.function(key)["path"]
        words = {path, path.rpartition("::")[2], path.partition("::")[0]}
        return {n for n, where in self.places.items() if any(name in words and (key[0] == at or key[0].startswith(at + "/")) for name, at in where)}

    def registers(self, key, row):
        if "_registers" not in row:
            row["_registers"] = row["kind"] in ("unsafe-block", "asm") and contracts.registers_only(self.source.text[key[0]], self.raw(key, row))
        return row["_registers"]

    @staticmethod
    def raw(key, row):
        return {"line": row["_place"][1], "column": row["_place"][2]}

    def pointers(self, unit, key):
        """The variables and fields with a function, no closure, that ordinary or trusted code calls."""
        if self.verified(key):
            return set()
        text, inside, found = self.body(key), re.sub(r"\basm!\s*\(", "asm!(", self.body(key, whole=False)), set()
        while (at := inside.find("asm!(")) >= 0:
            inside = inside[:at] + inside[at + 4 + len(closed(inside, at + 4)):]
        for name in set(re.findall(r"(?<![\w.:$!])([a-z_]\w*)\s*\(", inside)) - NO_CALLS:
            if self.source.meant(unit.by_name, key[0], name):
                continue
            # What a parameter, `let` or a pattern says of this name.
            for m in re.finditer(rf"\b{name}\s*:\s*([^,;=]*)|\blet\s+(?:mut\s+)?{name}\s*=\s*([^;]*)|\b(?:Some|Ok)\(\s*{name}\s*\)\s*=", text):
                bound = (m[1] or m[2] or "").strip()
                generic = re.fullmatch(r"&?\s*(?:mut\s+)?([A-Z]\w*)\)?", bound)
                if not (re.match(r"(?:&\s*)?(?:mut\s+)?(?:impl\s+)?Fn|(?:move\s*)?(?:#\[.*?\]\s*)*\|", bound)
                        or generic and re.search(rf"\b{generic[1]}\s*:\s*Fn", text)):
                    found.add(name)
        if re.search(r"\(\s*\*?\(?[\w.*]+\.[a-z_]\w*\)?\s*\)\s*\(", inside):
            found.add("a field")
        return found

    def endings(self, nodes, edges, arch):
        """What may keep a function from its end."""
        endless, loops, system, callback, around = set(), set(), set(), set(), set()
        for node in nodes:
            key = node[1]
            f = self.function(key)
            macros = " ".join(node[0].expansions(key))
            if SYSTEM.search(macros):
                system.add(f["path"])
            elif macros and not self.verified(key) and (LOOP.search(macros) or "asm!" in macros and AGAIN.search(macros)):
                loops.add(f["path"])
            if self.pointers(node[0], key):
                callback.add(f["path"])
            if not self.verified(key) and {"loop", "while", "for"} & set(f["mentions"]) and LOOP.search(self.body(key)):
                loops.add(f["path"])
            for row in self.rows[key]:
                if arch not in row["_arches"]:
                    continue
                if row["kind"] == "no-decreases":
                    endless.add(f["path"])
                if CALLBACK.search(row["provable"] + " " + row["basis"]):
                    callback.add(f["path"])
                if row["kind"] == "asm":
                    text = asm_text(self.source.text[key[0]], self.raw(key, row))
                    if SYSTEM.search(text):
                        system.add(f["path"])
                    elif AGAIN.search(text):
                        loops.add(f["path"])
        # A circle of calls needs a measure; Verus asks for one if all of it is verified.
        for circle in circles(edges):
            if not all(self.verified(key) for _, key in circle):
                around |= {self.function(key)["path"] for _, key in circle}
        return endless, loops, system, callback, around

    def verdicts(self, symbol, arch):
        entry = self.entries.get((symbol, arch))
        if entry is None:
            return "-", *[f"{NONE}: not in the library of this target"] * 3, "-"
        if entry["kind"] == "data":
            return entry["unit"], *[f"{NONE}: an object, no function"] * 3, "-"
        own, edges, assembly, lost = self.closure(symbol, arch)
        nodes = set(edges)
        helped = any(self.verified(key) for _, key in nodes)
        ordinary, bare, used = self.safety(nodes, arch)
        entries = {self.function(key)["path"] for _, key in own}
        lacks = []
        if assembly:
            lacks.append(f"{CODE} {named(assembly)}")
        if entries & ordinary:
            lacks.append(ENTRY)
        if ordinary - entries:
            lacks.append(f"{OTHER}: {named(ordinary - entries)}")
        if bare:
            lacks.append(f"{TRUST}: {named(bare)}")
        if lost:
            lacks.append(f"no source found for {named(lost)}")
        safety = self.verdict(lacks, helped)

        stated = own and all(self.verified(key) and "ensures" in self.function(key)["mentions"] for _, key in own)
        owner = entry["unit"]
        unit = owner.replace("_", "-") if owner.startswith("velc_") else next(
            (p.split("/")[1].removeprefix("velc-") for n, p, _ in self.source.units if n == owner), "")
        checked = bounded.kinds(unit)
        by_kani = [checked[n] for n in (symbol, *(n.rpartition("::")[2] for n in entry["names of the place"].split())) if n in checked]
        if symbol in self.whole:
            if not stated:
                raise SystemExit(f"{symbol}: WHOLE names it, but it is not verified with an `ensures`")
            result = self.verdict(lacks, True)
        elif by_kani and arch != "aarch64":
            result = f"{PARTLY}: Kani compares it with musl for AArch64 only"
        elif by_kani:
            result = f"{LIMITS}: {'; '.join(sorted(set(by_kani)))}" if any(by_kani) else COMPLETE
        elif any(self.verified(key) and "ensures" in self.function(key)["mentions"] for _, key in nodes):
            result = f"{PARTLY}: {self.left.get(symbol) or 'no contract states the whole result'}"
        else:
            result = f"{NOT}: no contract about it"

        endless, loops, system, callback, around = self.endings(nodes, edges, arch)
        if any(self.function(key)["types"][-1] == "!" for _, key in own):
            ends = f"{NONE}: it does not return"
        else:
            lacks = []
            for texts, what in ((assembly, "assembly of"), (endless, "may run for ever:"), (loops, "a loop without a measure:"),
                                (around, "calls that may go round:"), (callback, "a function that it gets returns:"),
                                (system, "a system call returns:"), (lost, "no source found for")):
                if texts:
                    lacks.append(f"{what} {named(texts)}")
            ends = self.verdict(lacks, helped or not (assembly or loops or around or lost))
            # The objects know better than a search for names.
            if ends == PROVEN and (more := self.marks(symbol, arch)):
                raise SystemExit(f"{symbol} on {arch}: its objects have {' and '.join(sorted(more))}, but no source of it was found")
            if ends == PROVEN and not all(self.verified(key) for _, key in nodes):
                measured = {self.function(key)["path"] for _, key in nodes
                            if self.verified(key) and {"loop", "while", "for"} & set(self.function(key)["mentions"])}
                ends = f"{FORM}, not by Verus" + (f"; by Verus only the loops of {named(measured)}" if measured else "")
        return entry["unit"], safety, result, ends, " ".join(sorted(used, key=lambda n: (n[0], int(n[1:])))) or "-"

    @staticmethod
    def verdict(lacks, helped):
        return PROVEN if not lacks else f"{PARTLY if helped else NOT}: {'; '.join(lacks)}"


def circles(edges):
    """The groups of functions that may call each other again (Tarjan)."""
    number, low, stack, on, found = {}, {}, [], set(), []
    for root in edges:
        if root in number:
            continue
        todo = [(root, iter(edges[root]))]
        number[root] = low[root] = len(number)
        stack.append(root)
        on.add(root)
        while todo:
            node, rest = todo[-1]
            for other in rest:
                if other not in number:
                    number[other] = low[other] = len(number)
                    stack.append(other)
                    on.add(other)
                    todo.append((other, iter(edges[other])))
                    break
                if other in on:
                    low[node] = min(low[node], number[other])
            else:
                todo.pop()
                if todo:
                    low[todo[-1][0]] = min(low[todo[-1][0]], low[node])
                if low[node] == number[node]:
                    group = set()
                    while node not in group:
                        group.add(stack.pop())
                    on -= group
                    if len(group) > 1 or node in edges[node]:
                        found.append(group)
    return found


def public():
    return sorted({n for surface in ("static", "dynamic") for n in (ROOT / f"abi/musl/{surface}.txt").read_text().split()})


def entries():
    with open(ROOT / ENTRIES, newline="") as f:
        return list(csv.DictReader(f, delimiter="\t", quoting=csv.QUOTE_NONE))


def table(everything):
    return [(name, arch, *everything.verdicts(name, arch)) for name in public() for arch in ledger.ARCHES]


def kind(verdict):
    return next(v for v in VERDICTS if verdict.startswith(v))


def summary(rows):
    """The counts, and what is the only thing that safety lacks."""
    lines = ["# Proof map: counts", "",
             "Made by `verification/proof_map.py` from [the map](proof-map.tsv); do not edit.",
             "The script says at its start what the words mean.",
             "", f"There are {len(public())} names in the libraries of musl 1.2.6.", "",
             "Only the first two columns are proofs. `By form` says that there is no loop, no circle of calls, no system call and no",
             "function of the program; it is about termination only.", "",
             "| target | question | " + " | ".join(VERDICTS) + " |", "| --- | --- |" + " ---: |" * len(VERDICTS)]
    for arch in ledger.ARCHES:
        for at, what in ((3, "safety"), (4, "result"), (5, "termination")):
            count = collections.Counter(kind(r[at]) for r in rows if r[1] == arch)
            lines.append(f"| {arch} | {what} | " + " | ".join(str(count[v]) for v in VERDICTS) + " |")
    alone = ((ENTRY, "only its entry inside `verus!`"), (OTHER, "only other ordinary Rust inside `verus!`"),
             (TRUST, "only a named assumption for trusted places"), (CODE, "only assembly"))
    lines += ["", "## What is missing alone", "", "Functions whose safety lacks one thing only. An entry that is moved into `verus!` still needs its own proof.", "",
              "| target | " + " | ".join(name for _, name in alone) + " |", "| --- |" + " ---: |" * len(alone)]
    for arch in ledger.ARCHES:
        single = [part for r in rows if r[1] == arch and kind(r[3]) in (PARTLY, NOT) for part in [r[3].partition(": ")[2]] if ";" not in part]
        lines.append(f"| {arch} | " + " | ".join(str(sum(part.startswith(what) for part in single)) for what, _ in alone) + " |")
    return "\n".join(lines) + "\n"


def resolution_test(rows):
    """Plant collisions in two modules that the same unit ships."""
    here, there = (f"crates/velc-base/src/{name}.rs" for name in ("auxv", "alone"))
    first, second = (f"crates/velc-base/src/{name}.rs" for name in ("probe_one", "probe_two"))
    sibling = "pub fn duplicate() {} pub struct Shared; impl Shared { pub fn make() {} pub fn probe(&self) {} }"
    plants = {
        first: sibling, second: sibling,
        "crates/velc-rt/src/standalone.rs": """
mod consumer {
    use velc_base::auxv::relay::*;
    fn cross_crate() { renamed(); }
}
""",
        "crates/velc-base/src/lib.rs": "\nuse crate::alone::planted as forwarded;\nmod a { pub mod common { pub fn unique() {} } }\n",
        here: """
use crate::alone::{self as other, Far, planted as imported};
use super::forwarded;
#[path = "probe_one.rs"] pub mod common;
mod glob_source {
    pub fn step() {}
    pub mod inner { pub fn deeper() {} }
    macro_rules! make { ($name:ident) => { pub fn $name() {} }; }
    make!(generated);
    macro_rules! via_macro { () => { step(); }; }
    pub(crate) use via_macro as invoke;
}
mod relay { pub use super::glob_source::{self as origin, *}; pub use origin::step as renamed; }
mod outer {
    use super::relay::*;
    pub mod nested {
        use super::*;
        use origin::inner::*;
        fn nested_glob() { deeper(); }
        fn by_rename() { renamed(); }
        fn by_generated() { generated(); }
        fn macro_alias() { invoke!(); }
        fn by_glob_module() { inner::deeper(); }
    }
}
mod other_source { pub fn step() {} }
mod collision {
    use super::{glob_source::*, other_source::*};
    fn by_globs() { step(); }
}
mod isolated {
    fn only_here() { use super::glob_source::*; step(); }
    fn no_import() { step(); }
}
mod circle_a { pub use super::circle_b::*; pub fn around() {} }
mod circle_b { pub use super::circle_a::*; }
fn by_reexport() { circle_b::around(); }
fn by_module() { crate::alone::common::duplicate(); }
fn by_local_module() { common::duplicate(); }
fn by_relative_module() { other::common::duplicate(); }
fn by_full_type() { crate::auxv::common::Shared::make(); }
fn by_full_receiver(x: &crate::alone::common::Shared) { x.probe(); }
fn spaced_type(x: &crate :: alone :: common :: Shared) { x.probe(); }
fn by_parent() { forwarded(); }
struct Near;
impl Near {
    fn make() -> Self { Self::again() }
    fn again() -> Self { Near }
    fn check(&self) {}
}
fn planted() {}
fn by_path() { other::planted(); }
fn by_alias() { imported(); }
fn by_name() { planted(); }
mod inline {
    pub fn planted() {}
    fn local_call() { self::planted(); }
    fn bare_call() { planted(); }
    fn parent_call() { super::planted(); }
}
fn by_type() { Far::make(); }
fn by_receiver(x: &Near) { x.check(); }
fn ambiguous(x: impl Probe) { x.check(); }
fn both(x: &Near, y: &Far) { x.check(); y.check(); }
mod left { pub struct Same; impl Same { pub fn make() {} pub fn probe(&self) {} } }
mod right { pub struct Same; impl Same { pub fn make() {} pub fn probe(&self) {} } }
fn nested(x: &right::Same) { left::Same::make(); x.probe(); }
mod a { pub mod common { pub fn unique() {} } }
mod another {
    pub mod a { pub mod common { pub fn unique() {} } }
    fn relative() { a::common::unique(); }
}
fn suffix() { a::common::unique(); }
fn absolute() { crate::a::common::unique(); }
struct Wrapper { child: Far }
fn field(w: &Wrapper) { w.child.check(); }
fn spaced(child: &Near, w: &Wrapper) { w . child . check(); }
fn chained(child: &Near, w: &Wrapper) { w.inner. child.check(); }
fn shadow(x: &Near) { let (x, _) = source(); x.check(); }
fn arm(x: &Near, y: Option<Far>) { match y { Some(x) => x.check(), None => {} } }
fn conditional(x: &Near, y: Option<Far>) { if let Some(x) = y { x.check(); } }
fn closure(x: &Near) { let f = |x| x.check(); }
struct Record { x: Near }
fn literal(x: impl Probe) { let r = Record { x: Near }; x.check(); }
fn annotated() { let x: Near = Near; x.check(); }
impl Wrapper { fn own(&self) { self.child.check(); } }
fn local(x: &Near) { let x = unknown(); x.check(); }
fn each(x: &Near) { for x in values { x.check(); } }
fn repeated(x: &Near) { while let Some(x) = values { x.check(); } }
fn otherwise(x: &Near) { let Some(x) = value else { return }; x.check(); }
fn colon(x: &Near) { let r = Record { x: Near }; x.check(); }
fn shorthand(x: &Near) { let r = Record { x }; x.check(); }
fn fragment(x: &Near) { consume!(x); x.check(); }
fn returned() { unknown().check(); }
fn contract(x: &Near) requires valid(x), { x.check(); }
fn callback(cb: fn(x: &Near)) { x.check(); }
fn generic(x: &Near) { x.check::<()>(); }
fn generic_unknown(x: impl Probe) { x.check::<Option<fn()>>(); }
fn cycle() { return_path(); }
fn return_path() { cycle(); }
fn outside() { cycle(); }
""",
        there: """
#[path = "probe_two.rs"] pub mod common;
pub struct Far;
impl Far {
    pub fn make() -> Self { Far }
    pub fn again() -> Self { Far }
    pub fn check(&self) {}
}
pub fn planted() {}
"""}
    changed = {p: ("" if p in (first, second) else (ROOT / p).read_text()) + addition for p, addition in plants.items()}
    all_ = Everything(rows, changed=changed)
    unit = all_.unit("runtime", "aarch64")
    cases = {"by_path": {(there, "planted")}, "by_alias": {(there, "planted")}, "by_name": {(here, "planted")},
             "by_type": {(there, "Far::make")}, "Near::make": {(here, "Near::again")},
             "by_receiver": {(here, "Near::check")}, "ambiguous": {(here, "Near::check"), (there, "Far::check")}}
    for name in ("arm", "both", "shadow", "conditional", "closure", "literal", "annotated", "field",
                 "local", "each", "repeated", "otherwise", "colon", "shorthand", "fragment", "returned", "contract",
                 "spaced", "chained", "callback", "generic_unknown"):
        cases[name] = cases["ambiguous"]
    cases["inline::bare_call"] = cases["inline::local_call"] = {(here, "inline::planted")}
    cases["inline::parent_call"] = {(here, "planted")}
    for name, target in (("nested_glob", "inner::deeper"), ("by_rename", "step"), ("by_generated", "make!::$name"),
                         ("by_glob_module", "inner::deeper"), ("macro_alias", "step")):
        cases["outer::nested::" + name] = {(here, "glob_source::" + target)}
    cases["collision::by_globs"] = {(here, "glob_source::step"), (here, "other_source::step")}
    cases["isolated::only_here"] = {(here, "glob_source::step")}
    cases["isolated::no_import"] = set()
    cases["by_reexport"] = {(here, "circle_a::around")}
    cases["suffix"] = {(here, "a::common::unique")}
    cases["another::relative"] = {(here, "another::a::common::unique")}
    cases["absolute"] = {("crates/velc-base/src/lib.rs", "a::common::unique")}
    cases["generic"] = cases["by_receiver"]
    cases["by_parent"] = {(there, "planted")}
    cases["by_module"] = cases["by_relative_module"] = {(second, "duplicate")}
    cases["by_local_module"] = {(first, "duplicate")}
    cases["by_full_type"] = {(first, "Shared::make")}
    cases["spaced_type"] = cases["by_full_receiver"] = {(second, "Shared::probe")}
    cases["Wrapper::own"] = {(there, "Far::check")}
    cases["nested"] = {(here, "left::Same::make"), (here, "right::Same::probe")}
    keys = {all_.function(k)["path"]: k for k in unit.there if k[0] == here}
    for name, want in cases.items():
        got = {(k[0], all_.function(k)["path"]) for k in unit.calls(keys[name])}
        if got != want:
            raise SystemExit(f"--test: {name} reaches {got}, wanted {want}")
    cross = next(k for k in unit.there if all_.function(k)["path"] == "consumer::cross_crate")
    if set(unit.calls(cross)) != {keys["glob_source::step"]}:
        raise SystemExit("--test: lost the alias behind another crate's glob")
    edges = {keys[name]: unit.calls(keys[name]) for name in ("cycle", "return_path", "outside")}
    if circles(edges) != [{keys["cycle"], keys["return_path"]}]:
        raise SystemExit("--test: only the two functions with a way back form a circle")
    print(f"{len(cases) + 1} planted calls resolve and the circle excludes its caller")


def wrong():
    """What makes a function lose a verdict, and nothing else may keep it."""
    rows, integer = entries(), "crates/velc-integer/src/lib.rs"
    resolution_test(rows)
    source, doc = (ROOT / integer).read_text(), (ROOT / ASSUMPTIONS).read_text()

    def edit(right, bad):
        if source.count(right) != 1:
            raise SystemExit(f"--test: {right!r} is not there once")
        return {integer: source.replace(right, bad)}

    def verdict(name, at, arch="aarch64", **change):
        everything = Everything(change.pop("rows", rows), change.pop("whole", frozenset()), **change)
        return kind(everything.verdicts(name, arch)[at])
    right = Everything(rows)
    for name, at, want in (("abs", 1, PROVEN), ("abs", 2, PROVEN), ("abs", 3, PROVEN), ("getpid", 2, COMPLETE), ("close", 2, LIMITS),
                           ("__isalnum_l", 3, PROVEN), ("mbrtowc", 2, LIMITS), ("logb", 3, FORM), ("wait4", 3, PARTLY), ("quick_exit", 3, NONE), ("bsearch", 3, PARTLY),
                           ("swab", 1, PROVEN), ("environ", 1, NONE), ("exit", 3, NONE)):
        if kind(got := right.verdicts(name, "aarch64")[at]) != want:
            raise SystemExit(f"--test: {name} should be {want}, not {got}")
    # `linked!` and a macro whose grammar the scanner does not know hide these two.
    for name, at, want in (("sem_init", 1, "errno_pointer"), ("sem_wait", 3, "a system call returns")):
        if want not in (got := right.verdicts(name, "aarch64")[at]):
            raise SystemExit(f"--test: {name} should name {want}: {got}")
    # Two files that import a type: what its operators, or the end of its life, call is in the file of the type.
    for name, want in (("acosl", "<Q as Mul>::mul"), ("getgrouplist", "<Buf as Drop>::drop")):
        edges = right.closure(name, "aarch64")[1]
        if not any(right.function(k)["path"] == want and k[0] != at[1][0] for at, to in edges.items() for _, k in to):
            raise SystemExit(f"--test: {name} should reach {want}")
    # An entry does not call itself because the function that it calls has the same name.
    path, circle = "crates/velc-c/src/wchar.rs", "calls that may go round: wmemset"
    text = (ROOT / path).read_text()
    again = Everything(rows, changed={path: text.replace("wmem::wmemset(", "wmemset(")})
    if (circle in right.verdicts("wmemset", "aarch64")[3], circle in again.verdicts("wmemset", "aarch64")[3]) != (False, True):
        raise SystemExit("--test: only an entry that names itself calls itself")
    # The AArch64 half of a function with a call for each machine leads nowhere on x86-64.
    if kind(got := right.verdicts("thrd_yield", "x86_64")[2]) != NOT:
        raise SystemExit(f"--test: thrd_yield has no contract, but is {got}")
    for text, want in (("{ #[cfg(target_arch = \"x86_64\")] { a(1); } b(2) }", "{  b(2) }"), ("#[cfg(not(target_arch = \"aarch64\"))] let x = [a(1); 2]; b(x)", " b(x)"),
                       ("{ #[cfg(target_arch = \"x86_64\")] a(1) }", "{ }"), ("#[cfg(target_arch = \"aarch64\")] a(1); b(2)",) * 2):
        if on(text, "aarch64") != want:
            raise SystemExit(f"--test: {text!r} becomes {on(text, 'aarch64')!r}")
    head = re.search(r"^.*\bfn abs\(.*$", source, re.M)[0]
    planted = source.replace(head, head.replace("{", "{review_step(); ", 1))
    helper = "use vstd::prelude::*; verus! { #[verifier::external_body] pub fn review_step() {} }"
    module = "\nmod review_module { " + helper + " }\n"
    variants = [
        ("use self::review_module as helpers; use helpers::*;", "review_step()"),
        ("use self::review_module as alloc; use self::alloc::*;", "review_step()"),
        ("use alloc::*; use self::review_module as alloc;", "review_step()"),
        ("use self::review_module::{self as alloc}; use alloc::{self as vstd}; use vstd::*;", "review_step()"),
        ("mod alloc { pub use super::review_module::*; } use alloc::*;", "review_step()"),
        ("use self::review_module as alloc; use alloc::review_step as action;", "action()"),
        ("", "use self::review_module as alloc; use alloc::*; review_step()"),
        ('#[cfg(target_arch="aarch64")] use self::review_module as alloc; '
         '#[cfg(target_arch="x86_64")] use self::review_module as alloc; use alloc::*;', "review_step()"),
        ("mod relay { pub use super::review_module::review_step as action; } use self::relay as alloc; use alloc::*;", "action()"),
        ("use self::review_module as alloc; use alloc::*; macro_rules! invoke { () => { review_step() }; }", "invoke!()"),
        ("use self::review_module as r#alloc; use alloc::*;", "r#review_step()"),
        ("use self::review_module as alloc; use alloc::*;", 'let _ = "/*"; review_step /* call */ (); let _ = "*/"'),
        ("use self::review_module as alloc; use alloc::*; macro_rules ! spaced { () => { review_step() }; }", "spaced ! ()"),
    ]
    probes = "".join(f"mod case_{i} {{ {module} {imports} fn probe() {{ {call}; }} }}\n"
                     for i, (imports, call) in enumerate(variants))
    probes += """
mod origin {
    use vstd::prelude::*;
    macro_rules! make { ($name:ident) => { verus! { #[verifier::external_body] pub fn $name() {} } }; }
    make!(generated);
}
use self::origin::generated as renamed;
fn by_value() { (renamed)(); }
"""
    extra = "crates/velc-integer/src/extra.rs"
    probes += '#[path="extra.rs"] mod imported; fn by_file() { use self::imported as std; use std::*; review_step(); }'
    for imports in ("use self::review_module::*;", "use self::review_module as alloc; use alloc::*;"):
        glob = Everything(rows, changed={integer: planted + module + imports + probes, extra: helper})
        for arch in ledger.ARCHES:
            got = glob.verdicts("abs", arch)[1:4]
            if tuple(map(kind, got)) != (PARTLY, PARTLY, FORM) or not all("review_module::review_step" in v for v in got[:2]):
                raise SystemExit(f"--test: {arch} abs lost the trusted glob callee with {imports}: {got}")
            unit = glob.unit("core", arch)
            keys = {glob.function(k)["path"]: k for k in unit.there if k[0] in (integer, extra)}
            for i in range(len(variants)):
                if keys[f"case_{i}::review_module::review_step"] not in unit.calls(keys[f"case_{i}::probe"]):
                    raise SystemExit(f"--test: {arch} lost the callee with {variants[i]}")
            if keys["origin::make!::$name"] not in unit.calls(keys["by_value"]):
                raise SystemExit(f"--test: {arch} lost the renamed macro-generated function")
            if keys["review_step"] not in unit.calls(keys["by_file"]):
                raise SystemExit(f"--test: {arch} lost the callee behind #[path]")
    opaque = Everything(rows, changed={integer: planted + module + """
macro_rules! bring { ($m:ident) => { use self::review_module as $m; use $m::*; }; }
bring!(alloc);
mod nested { include!("extra.rs"); }
""", extra: helper})
    for arch in ledger.ARCHES:
        got = opaque.verdicts("abs", arch)[1:4]
        if any(kind(v) == PROVEN or "imports in" not in v or "include! in" not in v for v in got):
            raise SystemExit(f"--test: {arch} certified a unit with opaque bindings: {got}")
    cases = [
        ("a trusted entry", verdict("abs", 1, changed=edit(head, "#[verifier::external_body]\n" + head))),
        ("a loop that may run for ever", verdict("abs", 3, changed=edit(head, "#[verifier::exec_allows_no_decreases_clause]\n" + head))),
        ("a contract that nobody read", verdict("abs", 2)),
        ("an assumption that is not in the document", verdict("swab", 1, assumptions=re.sub(r"(?m)^\| I1 \|.*\n", "", doc))),
        ("a name that goes to other code", verdict("abs", 1, rows=[{**r, "names of the place": "-", "code names": "strlen"} if r["function"] == "abs" else r
                                                                      for r in rows if r["function"] != "abs" or r["kind"] == "code"], changed=edit(head, head.replace("abs(", "abs_of(")))),
    ]
    for what, got in cases:
        if got == PROVEN:
            raise SystemExit(f"--test: still proven with {what}")

    def refused(what, call):
        try:
            call()
        except SystemExit:
            return
        raise SystemExit(f"--test: accepted {what}")
    limited = {**bounded.COMPLETE, "rt": {"closing": "close"}}
    absent = {**bounded.COMPLETE, "aio": {"answers": "aio_error aio_return aio_read"}}
    saved = bounded.COMPLETE
    for what, table_, unit in (("a harness with a limit as complete", limited, "rt"), ("a function that the harness does not name", absent, "aio")):
        bounded.COMPLETE = table_
        refused(what, lambda: bounded.kinds(unit))
    bounded.COMPLETE = saved
    marked = [{**r, "code names": "!system-call"} if r["function"] == "abs" else r for r in rows]
    refused("an object with a system call that the source does not show", lambda: verdict("abs", 3, rows=marked))
    print(f"{len(cases)} wrong inputs lose the verdict, {len(variants) + 4} imports and opaque scopes checked on both targets, 3 are refused")


def main():
    if sys.argv[1:] not in ([], ["--check"], ["--test"]):
        raise SystemExit(__doc__)
    if sys.argv[1:] == ["--test"]:
        wrong()
        return
    rows = table(Everything(entries()))
    texts = {TABLE: "".join("\t".join(row) + "\n" for row in (COLUMNS, *rows)), SUMMARY: summary(rows)}
    for path, text in texts.items():
        if sys.argv[1:] == ["--check"]:
            old = (ROOT / path).read_text() if (ROOT / path).exists() else ""
            if old != text:
                changed = sorted(set(old.splitlines()) ^ set(text.splitlines()))
                raise SystemExit("\n".join([f"{path} is out of date; run verification/proof_map.py", *changed[:12]]))
        else:
            (ROOT / path).write_text(text)
    print(texts[SUMMARY])


if __name__ == "__main__":
    main()
