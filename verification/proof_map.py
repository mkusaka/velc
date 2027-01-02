#!/usr/bin/env python3
"""Say of every public function, for each target, what is proven of it.

usage: proof_map.py            write docs/porting/proof-map.tsv and proof-summary.md
       proof_map.py --check    fail if it is out of date
       proof_map.py --test     show that wrong inputs change the verdicts

There are three questions, each with a verdict of its own. It says who gave the
proof: `proven by Verus`, `proven on emitted bytes`, or `checked completely by Kani`.
`By form` is not a proof. Otherwise it is `checked within limits by Kani`, `partly`
or `not proven`, with what is missing, or `not applicable`, with the reason.

  safety       Everything that the function may call is code that Verus proves, or
               a trusted place whose judgement in the ledger names an assumption
               of docs/assumptions.md. Ordinary Rust is missing here even where it has
               no `unsafe`: nobody checks there what a contract asks for.
  result       Verus proves a contract that states the whole result (WHOLE), or an
               independent decoded-entry check proves the native result. Or Kani
               compares the wrapper result with musl on the target that runs the harness:
               completely, or within the limits named by the verdict. bounded.py lists
               the targets. A stubbed kernel, cancellation gate or assembly instruction
               is a premise, not part of the result proved by the harness.
  termination  Verus proves it if all code that the function reaches is verified, so that
               every loop and recursion has a measure. `By form` is not a whole-route Verus
               proof. It can combine measured Verus loops, straight-line ordinary Rust or
               assembly, and a separately checked bound for a source-pinned native loop.
               A caller-scope gap keeps a row partial even after its loop bounds are known.
               That a system call or a function of the program returns is nowhere
               assumed, so a function that has one is `partly` at best.

Kani gives nothing to safety and termination here.

`partly` means that some verified function takes part. Tests, also those on
every argument, property tests and fuzzing count for nothing here.

The calls come from the executable source by name, conservatively within that
scope, and between units by symbol. Parsed proof text supplies no calls.
Program-supplied callbacks (cookie readers, exit and atfork hooks, comparators,
signal handlers, etc.) can call any C function; their actions and additional
premises are not counted here. U8 marks reachable emitted indirect calls,
without saying which function the pointer targets. Known inherent
methods use their stated receiver type; unresolved methods still count for every
possible type with that name, so some apparent cycles are not real.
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
from asm import quad_leaf_termination, string_pad  # noqa: E402
from rust_text import block_end, mask  # noqa: E402

TABLE = "docs/porting/proof-map.tsv"
SUMMARY = "docs/porting/proof-summary.md"
ENTRIES = "docs/porting/entries.tsv"
ASSUMPTIONS = "docs/assumptions.md"
COLUMNS = ("function", "arch", "unit", "safety", "result", "termination", "assumptions")
PROVEN, COMPLETE, FORM = "proven by Verus", "checked completely by Kani", "by form"
LIMITS, PARTLY, NOT, NONE = "checked within limits by Kani", "partly", "not proven", "not applicable"
NATIVE = "proven on emitted bytes"
VERDICTS = (PROVEN, NATIVE, COMPLETE, FORM, LIMITS, PARTLY, NOT, NONE)
# Only entries with a full emitted-route result and a checked measure in the
# assembly gate. These independent proofs do not promote the Rust safety verdict.
NATIVE_ZERO_FORWARD = {"bzero", "explicit_bzero"}
NATIVE_MEMORY = {"strlen", "memcmp", "memcpy", "memmove", "memset"}
NATIVE_COPY_FORWARD = {"bcopy": "memmove", "mempcpy": "memcpy"}
NATIVE_WIDE_TRANSFER = {"wmemcpy": "memcpy", "wmemmove": "memmove"}
ENTRY, OTHER, TRUST, CODE = "the entry is ordinary Rust", "ordinary Rust:", "trusted without a named assumption", "assembly of"
# Functions whose contract was read and found to state everything that C says of the
# result. The script only checks that the function is verified and has an `ensures`.
WHOLE = set("""
isalnum isalpha isascii isblank iscntrl isdigit isgraph islower isprint ispunct isspace isupper isxdigit
tolower toupper toascii
__isalnum_l __isalpha_l __isblank_l __iscntrl_l __isdigit_l __isgraph_l __islower_l __isprint_l __ispunct_l
__isspace_l __isupper_l __isxdigit_l __tolower_l __toupper_l
isalnum_l isalpha_l isblank_l iscntrl_l isdigit_l isgraph_l islower_l isprint_l ispunct_l isspace_l isupper_l isxdigit_l tolower_l toupper_l
abs labs llabs imaxabs div ldiv lldiv imaxdiv ffs ffsl ffsll
__signbit __signbitf finite finitef
ns_get16 ns_get32 ns_put16 ns_put32
__sched_cpucount
htons ntohs htonl ntohl inet_lnaof inet_netof inet_makeaddr
gethostent getnetent getnetbyaddr getnetbyname getservent gethostid getspent lckpwdf ulckpwdf
ether_line ether_hostton ether_ntohost
__freadable __fwritable __flbf __fbufsize __fpending __freadahead __freading __fwriting __fsetlocking __fmodeflags
__freadptr __freadptrinc __fseterr __fpurge fpurge
cfgetispeed cfgetospeed cfmakeraw grantpt
wmemchr wmemcmp a64l
strcmp strncmp strcoll strcoll_l __strcoll_l strverscmp
strchr strchrnul index strrchr rindex strspn strcspn strpbrk
memchr memrchr bsearch qsort strstr strcasestr gmtime_r timegm strtok_r
strcat strncat strlcpy strlcat strcpy stpcpy strncpy stpncpy
wcscmp wcsncmp wcscoll wcscoll_l __wcscoll_l
atoi atol atoll
strtol strtoll strtoimax strtoul strtoull strtoumax
__strtol_internal __strtoll_internal __strtoimax_internal __strtoul_internal __strtoull_internal __strtoumax_internal
pthread_equal thrd_equal
pthread_attr_getscope pthread_attr_setscope pthread_attr_getdetachstate pthread_attr_getinheritsched
pthread_attr_getschedpolicy pthread_attr_getschedparam pthread_attr_getguardsize pthread_attr_getstacksize
pthread_mutexattr_gettype pthread_mutexattr_getrobust pthread_mutexattr_getprotocol pthread_mutexattr_getpshared
pthread_condattr_getclock pthread_condattr_getpshared pthread_barrierattr_getpshared
pthread_mutexattr_settype pthread_mutexattr_setpshared pthread_condattr_setclock pthread_condattr_setpshared pthread_barrierattr_setpshared
pthread_attr_destroy pthread_barrierattr_destroy pthread_condattr_destroy pthread_mutexattr_destroy
pthread_rwlockattr_destroy pthread_rwlock_destroy
posix_spawnattr_getschedparam posix_spawnattr_setschedparam posix_spawnattr_getschedpolicy posix_spawnattr_setschedpolicy
posix_spawnattr_init posix_spawnattr_destroy posix_spawnattr_getflags posix_spawnattr_setflags
posix_spawnattr_getpgroup posix_spawnattr_setpgroup posix_spawnattr_getsigdefault posix_spawnattr_setsigdefault
posix_spawnattr_getsigmask posix_spawnattr_setsigmask
pathconf fpathconf utmpname utmpxname
getutent getutid getutline pututline getutxent getutxid getutxline pututxline
creal crealf cimag cimagf cproj cprojf
__fpclassify __fpclassifyf copysign copysignf
iswctype iswalnum iswalpha iswblank iswcntrl iswdigit iswgraph iswlower iswprint iswpunct iswspace iswupper iswxdigit
__iswctype_l __iswalnum_l __iswalpha_l __iswblank_l __iswcntrl_l __iswdigit_l __iswgraph_l __iswlower_l
__iswprint_l __iswpunct_l __iswspace_l __iswupper_l __iswxdigit_l
iswctype_l iswalnum_l iswalpha_l iswblank_l iswcntrl_l iswdigit_l iswgraph_l iswlower_l
iswprint_l iswpunct_l iswspace_l iswupper_l iswxdigit_l
towlower towupper towctrans __towlower_l __towupper_l __towctrans_l towlower_l towupper_l towctrans_l
wctype wctrans __wctype_l __wctrans_l wctype_l wctrans_l
__libc_current_sigrtmin __libc_current_sigrtmax
nan nanf wcwidth wcswidth wcsnlen insque remque __month_to_secs __year_to_secs
""".split())
# Arm conjugation and rand_r retain their complete Kani results.
WHOLE_X86 = {"conj", "conjf", "rand_r"}
ID = re.compile(r"\b[A-Z]\d+\b")
CALLBACK_SCOPE = "U8"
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
# The scan of a C string for its end is a loop, although it stands in core.
SCAN = re.compile(r"\bCStr::from_ptr\b")
# Not the end of a range: `..f(x)` calls a function.
METHOD = re.compile(r"(?<!\.)\.\s*([A-Za-z_]\w*)\s*(?:::\s*<[^()]*?>\s*)?\(")
MACRO_WORD = re.compile(r"(?:(?<!\.)\.\s*|(?:[A-Za-z_]\w*\s*::\s*)*)[A-Za-z_]\w*")


def macro_words(text):
    return {re.sub(r"\s+", "", word) for word in MACRO_WORD.findall(text)}
PATH_AT_END = re.compile(r"(?<![\w.:])((?:\w+::)*\w+)\s*$")
FIELD_AT_END = re.compile(r"(?<![\w.:])(\w+(?:\.\w+)*)\s*$")
OPERATORS = {"add", "sub", "mul", "div", "rem", "neg", "eq", "ne", "cmp", "partial_cmp"}
ERASED_ARG = re.compile(r"(?:\w+\s*::\s*)*(?:Ghost|Tracked)\s*<")
TRANSPORT = re.compile(r"\{\s*(?:\w+\(\s*\w+\s*::\s*[A-Z][A-Z_0-9]*\s*\)\s*\}|"
                       r"unsafe\s*\{\s*(?:\w+::)*transmute\s*::\s*<[\w\s,]+>\s*\(\s*\w+\s*\)\s*\}\s*\})")
NOMINAL = re.compile(r"(?:&\s*(?:'\w+\s*)?(?:mut\s+)?)?((?:\w+\s*::\s*)*\w+)(?:\s*<[^>]*>)?")


def result_notes(groups):
    return {(symbol, arch): group.get("remaining_by_target", {}).get(arch, group["remaining"])
            for group in groups for symbol in group["symbols"] for arch in ledger.ARCHES}


def named(texts, limit=3):
    texts = sorted(set(texts))
    return ", ".join(texts[:limit]) + (f" and {len(texts) - limit} more" if len(texts) > limit else "")


def places(text):
    """The numbers of the assumptions, and the functions that the document names as the place of each.

    It writes "`f`, `g` in `path`", optionally followed by "(x86-64 only)",
    "`path` (`f`, `g`)", or "sem (`f`)" with a name of its first table.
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
        for names, path, arch in re.findall(listed + r" in `([^`]+)`(?: \((aarch64|x86-64) only\))?", where):
            found[number] |= {(n, full[path], arch.replace("-", "_")) for n in re.findall(r"`([^`]+)`", names) if path in full}
        for path, names in re.findall(r"`([^`]+)` \(" + listed + r"\)", where):
            found[number] |= {(n, full[path], "") for n in re.findall(r"`([^`]+)`", names) if path in full}
        for proof, names in re.findall(r"\b([a-z]+) \(" + listed, where):
            found[number] |= {(n, p, "") for n in re.findall(r"`([^`]+)`", names) for p in proofs.get(proof, ())}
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
IF_ARCH = re.compile(r'\bif\s+cfg!\(\s*target_arch\s*=\s*"(\w+)"\s*\)\s*(&&\s*!?\w+\s*)?\{')
ELSE = re.compile(r'\s*else\b\s*')
MACRO_GROUP = re.compile(r'\b\w+\s*!\s*(?:\w+\s+)?[({\[]')


def on(text, arch):
    """The text of a function without the blocks and statements that are for another machine."""
    code, at = mask(text), 0
    while m := ONLY.search(text, at):
        at = m.end()
        if code[m.start()] != "#":
            continue
        if (m[2] == arch) != bool(m[1]):
            continue
        depth = 0
        while at < len(text):
            c, at = code[at], at + 1
            depth += (c in "{([") - (c in "})]")
            if depth < 0:  # the last expression of a block
                at -= 1
                break
            if depth == 0 and c in ";,}":
                break
        text, code, at = text[:m.start()] + text[at:], code[:m.start()] + code[at:], m.start()
    at = 0
    # shortcut: other cfg! expressions stay conservative until their conditions are modeled.
    while m := IF_ARCH.search(text, at):
        at = m.end()
        if code[m.start():m.start() + 2] != "if" or code[at - 1] != "{" or m[1] == arch and m[2]:
            continue
        if any((block_end(code, macro.end() - 1) or len(code)) > m.start()
               for macro in MACRO_GROUP.finditer(code, 0, m.start())):
            continue  # Tokens passed to a macro need not be an executing conditional.
        end = block_end(code, at - 1)
        if end is None:
            continue
        chosen = (at - 1, end) if m[1] == arch else None
        if other := ELSE.match(code, end):
            start = other.end()
            if code[start:start + 1] != "{" or (end := block_end(code, start)) is None:
                continue  # Do not detach an else-if chain or an unknown block.
            if m[1] != arch:
                chosen = start, end
        text = text[:m.start()] + (text[slice(*chosen)] if chosen else "{}") + text[end:]
        code, at = mask(text), m.start()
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
        self.types = collections.defaultdict(list)
        for path in self.files:
            for type_name, fields in source.facts[path]["named_types"]:
                counts = collections.Counter(field for field, _ in fields)
                self.types[type_name].append({field: ty for field, ty in fields if counts[field] == 1})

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
        # A macro makes the name of a function: the words that its uses have in that place, or all of their words.
        self.macro = collections.defaultdict(set)
        for (path, i) in (k for n, keys in self.by_name.items() if "$" in n for k in keys):
            maker = source.facts[path]["functions"][i]["path"].split("!")[0].split("::")[-1]
            words = everything.passed(path, maker, source.facts[path]["functions"][i]["name"])
            for word in everything.given(path, maker) if words is None else words:
                self.macro[word].add((path, i))
        # `linked! { name }` declares a function of another unit.
        self.linked = {word for path in self.files for word in everything.given(path, "linked")}
        # Verified functions in a macro whose grammar the scanner does not know: their text up to the next one.
        self.unread = collections.defaultdict(str)
        for path in self.files:
            names = {f["name"] for f in source.facts[path]["functions"]}
            for text in (one for same in everything.macros[path].values() for one in same):
                if "verus!" in text:
                    for part in re.split(r"\bfn\s+(?=\w)", text)[1:]:
                        if (name := re.match(r"\w+", part)[0]) not in names:
                            self.unread[name] += part

    def calls(self, key):
        """Functions of the unit, and names of functions of others, that this function may call."""
        if key not in self.edges:
            source, (path, index) = self.all.source, key
            text = on(self.all.body(key, whole=False, executable=True), self.arch)
            # Destruction and coercions may be implicit. Mere use of an associated
            # constant is not arithmetic, even when its type implements operators.
            macros = " ".join(self.expansions(key))
            type_text = text + " " + " ".join(self.all.function(key)["types"])
            transport = not macros and TRANSPORT.fullmatch(mask(text).strip())
            found = {k for k, kind in self.hidden if re.search(rf"\b{kind}\b", type_text)
                     and (k[0] == path or source.named(path, k[0], kind, type_text))
                     and (not transport or self.all.function(k)["name"] not in OPERATORS)}
            calls = collections.defaultdict(list)
            for m in METHOD.finditer(text):
                calls[m[1]].append(m.start())
            macro_methods = {m[1] for m in METHOD.finditer(macros)}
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
            for word in {*source.facts[path]["functions"][index]["mentions"], *given, *macro_words(macros)}:
                short = re.split(r"\.|::", word)[-1]
                if word in given or ("." if word.startswith(".") else "") + short in used:
                    lookup = "::".join(word.split("::")[-2:])
                    choices = source.meant(self.by_name, path, lookup)
                    if "::" in word:
                        choices = self.qualified_choices(key, text, lookup, choices)
                        if word in given and not choices:
                            choices = self.by_name[short]  # Unresolved path: keep local possibilities, not a C symbol guess.
                    elif not word.startswith(".") and any(k[0] == path and self.all.function(k)["path"] == word for k in choices):
                        # A bare local name with a free definition cannot call an inherent method.
                        choices = [k for k in choices if not self.types.get(self.all.function(k)["path"].rpartition("::")[0])]
                    if word.startswith(".") and choices and short not in macro_methods:
                        found.update(self.method_choices(key, text, short, choices, calls[short]))
                    else:
                        found.update(choices or (self.macro.get(short, ()) if short in given or re.search(rf"(?<!\.)\b{short}\s*\(", text) else ()))
            # `self.field.f()` in a method `f` is of the type of the field, which is not its own type.
            f = self.all.function(key)
            others = re.sub(rf"\bself\.\w+\.{f['name']}\(", "", text)
            if key in found and "::" in f["path"] and not re.search(rf"(?:\.|::){f['name']}\s*(?:::<[^>()]*>)?\(", others):
                found.discard(key)
            # An entry `wmemcpy` that says only `wmem::wmemcpy` calls that one, not itself.
            here = {"self", "super", "crate", pathlib.PurePath(path).stem, *source.names.mounted[path]}
            if key in found and "::" not in f["path"] and (said := re.findall(rf"(?:(\w+)::)?\b{f['name']}\b", re.sub(rf"\bfn\s+{f['name']}\b", "", text))) \
                    and all(module and module not in here for module in said):
                found.discard(key)
            # A path that leads nowhere may be any function of this name, unless it is one of a library.
            for path_, short in re.findall(r"((?:\w+::)+)(\w+)\s*(?:::<[^()]*?>\s*)?(?=[(,);\]}]|as\b)", text + macros):
                parts = path_.split("::")[:-1]
                roots = {parts[0], *(full.split("::")[0] for alias, full in source.facts[path]["imports"] if alias == parts[0])}
                if short in self.by_name and not roots & LIBRARIES and not source.meant(self.by_name, path, f"{parts[-1]}::{short}"):
                    found.update(self.by_name[short])
                    self.guessed.add((path, path_ + short))
            # A name without a source here is that of another unit, if it is declared so.
            far = {word for word in used if word in self.linked or word in given and (word, self.arch) in self.all.entries}
            self.edges[key] = [*sorted(found), *sorted(word for word in far if not source.meant(self.by_name, path, word))]
        return self.edges[key]

    def qualified_choices(self, caller, text, word, choices):
        """A call in a known module is not an associated function of an arbitrary type in it."""
        path = caller[0]
        module, _, name = word.rpartition("::")
        if not choices or self.types.get(module):
            return choices
        source = self.all.source
        fact = source.facts[path]
        declared = [(file, cfg) for alias, file, around, cfg in fact["modules"] if alias == module and not around]
        f = self.all.function(caller)
        if declared and (f["path"] != f["name"] or re.search(r"\b(?:use|mod|fn|macro_rules)\b", mask(text))
                         or re.search(rf"::\s*{module}\s*::", mask(text))
                         or re.search(rf"\b{module}\b", self.all.body(caller).split("{", 1)[0])):
            return choices  # The file's outer mount need not be what an inner scope names.
        if len(declared) == 1 and not any(alias == module for alias, _ in fact["imports"]):
            file, cfg = declared[0]
            mounted = posixpath.normpath(f"{path.rpartition('/')[0]}/{file}")
            if self.arch in source.shipped(path, cfg).get(self.name, ()):
                free = [k for k in choices if k[0] == mounted and self.all.function(k)["path"] == name]
                if len(free) == 1:
                    return free
        imports = {target.split("::")[-1] for alias, target in source.facts[path]["imports"] if alias == module}
        if len(imports) != 1 or any(self.types.get(home) for home in imports):
            return choices
        known = {q for q, _ in choices if pathlib.PurePath(q).stem in imports}
        free = [k for k in choices if k[0] in known and self.all.function(k)["path"] == name]
        return free if len(known) == 1 and len(free) == 1 else choices

    def method_choices(self, key, text, name, choices, sites):
        """Narrow only calls with a stated receiver type and an identifiable inherent method.

        Every call site must resolve. Local inference, traits, macro expansions and
        ambiguous names fall back to the same wide set as before.
        """
        function = self.all.function(key)
        params = dict(function["parameters"])
        if sites and all(re.match(r"\.\s*\w+\s*\(\s*\)", text[site:]) and
                         (receiver := FIELD_AT_END.search(text[:site].rstrip())) and receiver[1] in params for site in sites):
            # The explicit call has no ordinary arguments, even if the receiver's
            # type is ambiguous. Keep old candidates if no matching arity is known.
            possible = [k for k in choices if not any(not re.match(r"(?:Ghost|Tracked)\s*<", t)
                        for _, t in self.all.function(k)["parameters"])
                        or "#[cfg" in self.all.body(k).split("requires", 1)[0]]
            owners = {self.all.function(k)["path"].rpartition("::")[0] for k in possible}
            choices = [k for k in choices if k in possible or self.all.function(k)["path"].rpartition("::")[0] not in owners]
        if "self" in function["types"]:
            params["self"] = function["path"].split("::")[-2]
        narrowed = set()
        for site in sites:
            prefix = text[:site].rstrip()
            ty = None
            if word := FIELD_AT_END.search(prefix):
                param, *fields = word[1].split(".")
                if param in params and not re.search(rf"\b(?:let|for|match)\b[^;{{}}]*\b{param}\b|\|[^|\n]*\b{param}\b[^|\n]*\||\b{param}\b[^;{{}}]*=>"
                        # Rebound by a pattern in braces, or a function inside this one.
                        rf"|\{{[^;{{}}]*\b{param}\b[^;{{}}]*\}}[\s),|]*(?:=(?!=)|=>|if\b|\|)|\bfn\s+\w+\s*[(<]", prefix):
                    ty = params[param]
                    for field in fields:
                        owner = self.type_owner(ty)
                        ty = self.types[owner][0].get(field) if owner else None
            elif prefix.endswith(")"):
                depth = 0
                for i in range(len(prefix) - 1, -1, -1):
                    depth += (prefix[i] == ")") - (prefix[i] == "(")
                    if depth == 0:
                        if word := PATH_AT_END.search(prefix[:i]):
                            callee = word[1]
                            targets = self.all.source.meant(self.by_name, key[0], callee)
                            if len(targets) == 1 and callee not in params and not re.search(rf"\blet\b[^;{{}}]*\b{callee}\b", prefix[:word.start()]):
                                ty = self.all.function(targets[0])["types"][-1]
                        break
            if not ty:
                return choices
            if name in {"addr", "with_addr"} and re.match(r"\*\s*(?:const|mut)\b", ty):
                continue  # Inherent operations of Rust raw pointers, not package methods.
            owner = self.type_owner(ty)
            exact = {k for k in choices if self.all.function(k)["path"].split("::")[-2:-1] == [owner]}
            if not exact:
                return choices
            narrowed |= exact
        return narrowed if sites else choices

    def type_owner(self, ty):
        if (nominal := NOMINAL.fullmatch(ty or "")) and len(self.types[owner := nominal[1].split("::")[-1].strip()]) == 1:
            return owner
        return None

    def expansions(self, key):
        """What the macros of this unit that a function uses put there, and the functions that only a macro has."""
        todo, seen = [self.all.body(key, whole=False, executable=True)], {}
        while todo:
            text = todo.pop()
            for name in re.findall(r"(?<!\.)\b(\w+)\s*\(", text):
                if name in self.unread and name + "()" not in seen:
                    seen[name + "()"] = self.unread[name]
                    todo.append(self.unread[name])
            for name in re.findall(r"\b(\w+)!\s*[({\[]", text):
                if name not in seen:
                    seen[name] = "".join(one for p in self.files for one in self.all.macros[p].get(name, ()))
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
        # Cache only within this source snapshot, including in the wrong-version tests.
        self.start = functools.cache(self.start)
        self.harness_kinds = functools.cache(bounded.kinds)
        self.named = functools.cache(self.named)
        self.pointers = functools.cache(self.pointers)
        self.lines = {path: text.splitlines() for path, text in self.source.text.items()}
        self.plain = {path: contracts.plain_text(text) for path, text in self.source.text.items()}
        self.macros = {}
        for path, text in self.plain.items():
            # The way that is taken is not known, so all ways of a macro count.
            self.macros[path] = collections.defaultdict(list)
            for m in re.finditer(r"macro_rules!\s*(\w+)\s*\{", text):
                self.macros[path][m[1]].append(closed(text, m.end() - 1))
        # A macro imported from a sibling file can make entries in its caller.
        self.macro_users = collections.defaultdict(set)
        for path, fact in self.source.facts.items():
            for name, _, _ in fact["uses"]:
                if name not in self.macros.get(path, {}):
                    self.macro_users[pathlib.PurePath(path).parent, name].add(path)
        self.entries = collections.defaultdict(list)
        for row in entries:
            self.entries[row["function"], row["arch"]].append(row)
        groups = json.loads((ROOT / "verification/coverage.json").read_text())
        self.left = result_notes(groups)
        self.termination_scope = {name: note for group in groups for name, note in group.get("termination_scope", {}).items()}
        # Calls that C allows and the entry contract does not admit: neither safety nor the result is proven for them.
        self.caller_scope = {name: note for group in groups for name, note in group.get("caller_scope", {}).items()}

    def function(self, key):
        return self.source.facts[key[0]]["functions"][key[1]]

    def unit(self, name, arch):
        if (name, arch) not in self.units:
            self.units[name, arch] = Unit(self, name, arch)
        return self.units[name, arch]

    def body(self, key, whole=True, executable=False):
        """The text of a function without comments, or of its block."""
        cache_key = key, whole, executable
        if cache_key not in self.bodies:
            row, column, first, left, last, right = self.function(key)["place"]
            lines = self.lines[key[0]]
            if first == 0:
                text = lines[row - 1][column:] if whole else ""
            else:
                row, column = (row, column) if whole else (first, left)
                part = [*lines[row - 1:last - 1], lines[last - 1][:right]]
                if executable:
                    for top, start, bottom, end in self.function(key)["erased"]:
                        if (top, start) >= (row, column) and (bottom, end) <= (last, right) and (top, start) < (bottom, end):
                            for line in range(top, bottom + 1):
                                i = line - row
                                lo = start if line == top else 0
                                hi = end if line == bottom else len(part[i])
                                part[i] = part[i][:lo] + " " * (hi - lo) + part[i][hi:]
                text = "\n".join([part[0][column:], *part[1:]])
            self.bodies[cache_key] = mask(text, literals=False) if executable else contracts.plain_text(text)
        return self.bodies[cache_key]

    def uses_text(self, path, macro):
        paths = {path}
        if macro in self.macros.get(path, {}):
            paths.update(self.macro_users[pathlib.PurePath(path).parent, macro])
        return "\n".join(self.plain[p] for p in sorted(paths))

    def given(self, path, macro):
        """The words in all uses of a macro in the file and its importing siblings."""
        text = self.uses_text(path, macro)
        return {w for m in re.finditer(rf"(?<!\w){re.escape(macro)}!\s*[({{\[]", text) for w in macro_words(closed(text, m.end() - 1))}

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
        for m in re.finditer(rf"(?<!\w){re.escape(macro)}!\s*[({{\[]", text):
            use = closed(text, m.end() - 1)[1:-1]
            fits = False
            for many, names in rows:
                parts = [split(row, ",") for row in (split(use, ";") if many else [use])]
                if all(len(row) == len(names) for row in parts):
                    fits = True
                    values = [row[names.index(name)] for row in parts] if name in names else []
                    if any("$" in v for v in values):
                        return None
                    found |= set().union(*(macro_words(v) for v in values))
            if not fits:
                return None
        return found if rows else None

    def used(self, key, more, arch):
        """The names that are called in a function, or stand where a value does: `f(`, `.f(`, `g(f)`, `[f, h]`."""
        def names(text):
            calls = METHOD.findall(text)
            values = re.findall(r"(?<![\w$])(?<!(?<!\.)\.)([A-Za-z_$]\w*)\s*(?:::\s*<[^()]*?>\s*)?(?=[(,);\]}]|as\b)", text)
            return set(values) | {"." + name for name in calls}
        text = on(self.body(key, whole=False, executable=True), arch)
        # A variable is no function: a name that is never called and that `let` introduces before any other use.
        own = {m[1] for m in re.finditer(r"\blet\s+(?:mut\s+)?(\w+)\b([^;]*)", text)
               if not re.search(rf"\b{m[1]}\b", text[:m.start()] + m[2]) and not re.search(rf"\b{m[1]}\s*(?:::|\()", text)}
        return names(text) - own | names(more)

    def start(self, symbol, arch, seen=(), common=False):
        """Count every alternative's gaps. Only common paths can contribute proof credit."""
        entries = self.entries.get((symbol, arch))
        if not entries or symbol in seen:
            return set(), set(), {symbol} if not entries else set()
        paths = [self.definition(entry, arch, seen, common) for entry in entries]
        functions, assembly, lost = zip(*paths)
        combine = set.intersection if common else set.union
        return combine(*functions), set.union(*assembly), set.union(*lost)

    def definition(self, entry, arch, seen, common):
        symbol = entry["function"]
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
            elif any(r["kind"] != "data" for r in self.entries.get((name, arch), ())) or ("::" in name and (name, arch) not in self.entries):
                more = self.start(name, arch, (*seen, symbol), common)
                found, assembly, lost = found | more[0], assembly | more[1], lost | more[2]
        return found, assembly, lost

    def marks(self, symbol, arch, root=None):
        """Check the object of this definition and every possible definition of its callees."""
        todo, seen, found = [symbol], set(), set()
        while todo:
            if (name := todo.pop()) not in seen:
                seen.add(name)
                entries = [root] if name == symbol and root is not None else self.entries.get((name, arch), ())
                for entry in entries:
                    names = entry["code names"].split()
                    found |= {n for n in names if n.startswith("!")}
                    todo += [n for n in names if (n, arch) in self.entries]
        return found

    def closure(self, symbol, arch, entry=None, common=False):
        """Everything that may run, and the calls among it."""
        found, assembly, lost = self.start(symbol, arch) if entry is None else self.definition(entry, arch, (), common)
        own, todo, edges = set(found), list(found), {}
        while todo:
            node = todo.pop()
            if node in edges:
                continue
            unit, key = node
            edges[node] = set()
            for other in unit.calls(key):
                if isinstance(other, str):
                    more = self.start(other, arch, common=common)
                    edges[node] |= more[0]
                    assembly, lost = assembly | more[1], lost | more[2]
                    continue
                f = self.function(other)
                if "$" in f["symbol"] or f["symbol"].startswith("__test_"):
                    continue
                if f["symbol"]:
                    more = self.start(f["symbol"], arch, common=common)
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
            # A proven entry can still rely on an erased argument supplied by its caller.
            places = self.named(key, arch)
            used |= places
            for row in self.rows[key]:
                if arch not in row["_arches"] or row["kind"] in PASSED or row["verus"] == ledger.PROVEN:
                    continue
                if self.registers(key, row):
                    continue
                names = {n for n in ID.findall(row["provable"] + " " + row["basis"]) if n in self.known} | places
                used |= names
                if not names and f["verus"]:
                    bare.add(f["path"])
        return ordinary, bare, used

    def named(self, key, arch):
        """Assumptions for the function or type at this place and target."""
        path = self.function(key)["path"]
        words = {path, path.rpartition("::")[2], path.partition("::")[0]}
        return {n for n, where in self.places.items() if any(name in words and (not target or target == arch)
                and (key[0] == at or key[0].startswith(at + "/")) for name, at, target in where)}

    def check_entry_premises(self, own, symbol, arch):
        for _, key in sorted(own, key=lambda node: node[1]):
            f = self.function(key)
            args = f["types"][:-1]
            if not f["exported"] or not self.verified(key) or not any(ERASED_ARG.match(t) for t in args):
                continue
            named = self.named(key, arch)
            missing = [] if "U3" in named else ["U3"]
            # A Rust reference already borrows; a raw pointer needs an entry precondition.
            # An erased history token alone, as in pathconf, lends no caller object.
            requires = re.split(r"\brequires\b", f["condition"])[-1] if f["requires"] else ""
            borrows = (any("&" in t and not ERASED_ARG.match(t) for t in args)
                       or any(re.match(r"\*\s*(?:const|mut)\b", t) and re.search(rf"\b{re.escape(arg)}\b", requires)
                              for arg, t in f["parameters"]))
            if f["path"] in ("bsearch", "qsort", "__qsort_r"):
                if "I18" not in named:
                    missing.append("I18")
            elif borrows and not any(n.startswith("I") and n != "I19" for n in named):
                missing.append("a caller-object premise (group I)")
            if missing:
                raise SystemExit(f"{symbol} on {arch}: {f['path']} lacks {' and '.join(missing)} for its erased C arguments")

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
        """What may keep a function from its end, and the checked native bounds."""
        endless, loops, system, callback, around, native = set(), set(), set(), set(), set(), set()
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
            if not self.verified(key) and SCAN.search(self.body(key)):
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
                        if (key[0] == str(string_pad.SOURCE.relative_to(ROOT)) and f["path"] == "pad_at"
                                and "V4" in self.named(key, arch)):
                            try:
                                string_pad.check_source(self.source.text[key[0]])
                            except ValueError:
                                pass  # A changed template has no checked bound.
                            else:
                                native.add(f["path"])
                                continue
                        loops.add(f["path"])
        # A circle of calls needs a measure; Verus asks for one if all of it is verified.
        for circle in circles(edges):
            if not all(self.verified(key) for _, key in circle):
                around |= {self.function(key)["path"] for _, key in circle}
        return endless, loops, system, callback, around, native

    def verdicts(self, symbol, arch):
        entries = self.entries.get((symbol, arch))
        if not entries:
            return "-", *[f"{NONE}: not in the library of this target"] * 3, "-"
        rows = [self.implementation(symbol, arch, entry) for entry in entries]
        if len(rows) == 1:
            return rows[0]
        owners = " ".join(sorted({row[0] for row in rows}))
        weakest = [max(column, key=lambda v: VERDICTS.index(kind(v))) for column in list(zip(*rows))[1:4]]
        if kind(weakest[0]) in (PARTLY, NOT):
            # One implementation has the weakest class, but the gaps of all count.
            own, edges, assembly, lost = self.closure(symbol, arch)
            weakest[0] = f"{kind(weakest[0])}: {'; '.join(self.gaps(own, set(edges), assembly, lost, arch)[0])}"
        used = {n for row in rows for n in row[4].split() if n != "-"}
        return owners, *weakest, " ".join(sorted(used, key=lambda n: (n[0], int(n[1:])))) or "-"

    def gaps(self, own, nodes, assembly, lost, arch):
        """What safety lacks, and the assumptions."""
        ordinary, bare, used = self.safety(nodes, arch)
        entries = {self.function(key)["path"] for _, key in own}
        lacks = []
        if assembly:
            lacks.append(f"{CODE} {named(assembly)}")
        if entries & ordinary:
            lacks.append(ENTRY)
        if ordinary - entries:
            lacks.append(f"{OTHER} {named(ordinary - entries)}")
        if bare:
            lacks.append(f"{TRUST}: {named(bare)}")
        if lost:
            lacks.append(f"no source found for {named(lost)}")
        return lacks, used

    def implementation(self, symbol, arch, entry):
        if entry["kind"] == "data":
            return entry["unit"], *[f"{NONE}: an object, no function"] * 3, "-"
        own, edges, assembly, lost = self.closure(symbol, arch, entry)
        nodes = set(edges)
        credit = self.closure(symbol, arch, entry, common=True)[1]
        helped = any(self.verified(key) for _, key in credit)
        lacks, used = self.gaps(own, nodes, assembly, lost, arch)
        if symbol in self.caller_scope:
            lacks.append(self.caller_scope[symbol])
        safety = self.verdict(lacks, helped)
        if safety == PROVEN:
            self.check_entry_premises(own, symbol, arch)

        stated = own and all(self.verified(key) and "ensures" in self.function(key)["mentions"] for _, key in own)
        owner = entry["unit"]
        unit = owner.replace("_", "-") if owner.startswith("velc_") else next(
            (p.split("/")[1].removeprefix("velc-") for n, p, _ in self.source.units if n == owner), "")
        checked = self.harness_kinds(unit, arch)
        by_kani = [checked[n] for n in (symbol, *(n.rpartition("::")[2] for n in entry["names of the place"].split())) if n in checked]
        if symbol in self.whole or arch == "x86_64" and symbol in WHOLE_X86:
            if not stated:
                raise SystemExit(f"{symbol}: whole-result inventory names it without a verified `ensures`")
            result = self.verdict(lacks, True)
        elif by_kani:
            result = f"{LIMITS}: {'; '.join(sorted(set(by_kani)))}" if any(by_kani) else COMPLETE
        elif any(self.verified(key) and "ensures" in self.function(key)["mentions"] for _, key in credit):
            result = f"{PARTLY}: {self.left.get((symbol, arch)) or 'no contract states the whole result'}"
        else:
            result = f"{NOT}: no contract about it"

        endless, loops, system, callback, around, native = self.endings(nodes, edges, arch)
        marks = self.marks(symbol, arch, entry)
        if "!pointer-call" in marks:
            used.add(CALLBACK_SCOPE)
        if any(self.function(key)["types"][-1] == "!" for _, key in own):
            ends = f"{NONE}: it does not return"
        else:
            lacks = []
            for texts, what in ((assembly, "assembly of"), (endless, "may run for ever:"), (loops, "a loop without a measure:"),
                                (around, "calls that may go round:"), (callback, "a function that it gets returns:"),
                                (system, "a system call returns:"), (lost, "no source found for")):
                if texts:
                    lacks.append(f"{what} {named(texts)}")
            if symbol in self.termination_scope:
                lacks.append(self.termination_scope[symbol])
            ends = self.verdict(lacks, helped or not (assembly or loops or around or lost))
            # The objects know better than a search for names.
            if ends == PROVEN and marks:
                raise SystemExit(f"{symbol} on {arch}: its objects have {' and '.join(sorted(marks))}, but no source of it was found")
            if ends == PROVEN and not all(self.verified(key) for _, key in nodes):
                measured = {self.function(key)["path"] for _, key in nodes
                            if self.verified(key) and {"loop", "while", "for"} & set(self.function(key)["mentions"])}
                ends = f"{FORM}, not by Verus" + (f"; by Verus only the loops of {named(measured)}" if measured else "")
                if native:
                    ends += f"; checked native bound: {named(native)}"
            if symbol == "mbsnrtowcs" and arch == "aarch64" and kind(ends) in (FORM, PROVEN):
                ends = f"{PARTLY}: the shipped C entry has no direct termination evidence"
        if arch == "aarch64" and symbol in quad_leaf_termination.PREMISES:
            if owner != "quad" or entry["kind"] != "code" or entry["code names"] != "-":
                raise SystemExit(f"{symbol} on {arch}: native leaf entry or call scope changed")
            premise = quad_leaf_termination.PREMISES[symbol]
            if (symbol, "crates/velc-quad/src/abi.rs", arch) not in self.places.get(premise, ()):
                raise SystemExit(f"{symbol} on {arch}: native return bound must disclose {premise}")
            ends = NATIVE
            used.add(premise)
        if symbol == "bcmp":
            if (owner != "core" or entry["kind"] != "code" or entry["code names"] != "memcmp"
                    or "!system-call" in marks or not {"I15", "V3", "V16"} <= used):
                raise SystemExit(f"{symbol} on {arch}: native comparison forwarding scope changed")
            result, ends = NATIVE, NATIVE
        if symbol == "__cxa_finalize":
            if owner != "runtime" or entry["kind"] != "code" or entry["code names"] != "-" or "V13" not in used:
                raise SystemExit(f"{symbol} on {arch}: native no-op entry or premise changed")
            result = NATIVE
        if symbol in NATIVE_ZERO_FORWARD:
            if (owner != "core" or entry["kind"] != "code" or entry["code names"] != "memset"
                    or "!system-call" in marks or not {"I15", "V3", "V15"} <= used):
                raise SystemExit(f"{symbol} on {arch}: native zero forwarding scope changed")
            result, ends = NATIVE, NATIVE
        if symbol in NATIVE_MEMORY:
            if owner != "core" or entry["kind"] != "code" or marks & {"!system-call", "!pointer-call"}:
                raise SystemExit(f"{symbol} on {arch}: native proof entry or call scope changed")
            if "V3" not in used:
                raise SystemExit(f"{symbol} on {arch}: native proof must disclose V3")
            result, ends = NATIVE, NATIVE
        if symbol in NATIVE_COPY_FORWARD:
            if (owner != "core" or entry["kind"] != "code" or entry["code names"] != NATIVE_COPY_FORWARD[symbol]
                    or "!system-call" in marks or not {"I15", "V3", "V14"} <= used):
                raise SystemExit(f"{symbol} on {arch}: native copy forwarding scope changed")
            result, ends = NATIVE, NATIVE
        if symbol in NATIVE_WIDE_TRANSFER:
            if (owner != "velc_c" or entry["kind"] != "code" or entry["code names"] != NATIVE_WIDE_TRANSFER[symbol]
                    or "!system-call" in marks or not {"I15", "V3", "V17"} <= used):
                raise SystemExit(f"{symbol} on {arch}: native wide transfer scope changed")
            result, ends = NATIVE, NATIVE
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
             "Only the first three columns are proofs. The emitted-byte result and termination checks run in the assembly gate.",
             "`By form` says that there is no loop, no circle of calls, no system call and no",
             "function of the program; it is about termination only.", "",
             f"`{CALLBACK_SCOPE}` marks reachable emitted indirect calls. Program-supplied callbacks (for example cookie readers,",
             "exit and atfork hooks, comparators, or signal handlers) can call any C function. What those functions do,",
             "and any additional premises they need, are not counted here. An indirect marker does not identify its target.", "",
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


def wrong_calls(rows, path, source):
    """The resolver must not erase executable calls along with proof text."""
    example = r'''
fn attribution_ghost_only() {}
fn attribution_in_both() {}
fn attribution_arm() {}
fn attribution_x86() {}
fn attribution_cfg_branch() {
    if cfg!(target_arch = "x86_64") { attribution_x86(); } else { attribution_arm(); }
}
fn attribution_literal() {
    let _ = r#"if cfg!(target_arch = "x86_64") {"#;
    attribution_in_both();
}
#[inline(always)]
fn attribution_inline() { attribution_in_both(); }
trait AttributionCall { fn attribution_method(&self); }
struct AttributionReceiver;
impl AttributionCall for AttributionReceiver { fn attribution_method(&self) {} }
impl AttributionReceiver { fn attribution_in_both(&self) {} }
fn attribution_indirect(indirect: fn()) { indirect(); }
fn attribution_dynamic(receiver: &dyn AttributionCall) { receiver.attribution_method(); }
struct AttributionOther;
impl AttributionOther { fn attribution_in_both(&self) {} }
fn attribution_known(known: &AttributionReceiver) { known.attribution_in_both(); }
fn attribution_mixed(known: &AttributionReceiver) {
    let other = AttributionOther;
    known.attribution_in_both();
    other.attribution_in_both();
}
struct AttributionHolder { known: AttributionOther }
fn attribution_let(known: &AttributionReceiver, d: AttributionHolder) { let AttributionHolder { known } = d; known.attribution_in_both(); }
fn attribution_match(known: &AttributionReceiver, d: AttributionHolder) { match d { AttributionHolder { known } => known.attribution_in_both() } }
fn attribution_nested(known: &AttributionReceiver) { fn attribution_inner(known: &AttributionOther) { known.attribution_in_both(); } attribution_inner(&AttributionOther); }
fn attribution_end(end: usize) -> usize { end }
fn attribution_range(n: usize) { for _ in 0..attribution_end(n) {} }
verus! {
    fn attribution_test() {
        proof { attribution_ghost_only(); attribution_in_both(); }
        attribution_in_both();
        attribution_inline();
        #[cfg(target_arch = "aarch64")]
        attribution_arm();
    }
}
'''
    after = Everything(rows, changed={path: source + example})
    for arch in ledger.ARCHES:
        unit = after.unit("core", arch)

        def key(name):
            found, = (k for k in unit.by_name[name] if k[0] == path)
            return found

        def calls(name):
            return {after.function(k)["path"] if not isinstance(k, str) else k for k in unit.calls(key(name))}

        expected = {"attribution_in_both", "attribution_inline"}
        if arch == "aarch64":
            expected.add("attribution_arm")
        if calls("attribution_test") != expected or calls("attribution_inline") != {"attribution_in_both"}:
            raise SystemExit(f"--test: ghost erasure lost or added a direct, inlined or cfg call on {arch}")
        if calls("attribution_cfg_branch") != {"attribution_arm" if arch == "aarch64" else "attribution_x86"}:
            raise SystemExit(f"--test: cfg! branch attributed to the wrong target on {arch}")
        if calls("attribution_literal") != {"attribution_in_both"}:
            raise SystemExit(f"--test: raw string swallowed a call on {arch}")
        if "indirect" not in after.pointers(unit, key("attribution_indirect")) or not any(
                name.endswith("::attribution_method") and "AttributionReceiver" in name for name in calls("attribution_dynamic")):
            raise SystemExit(f"--test: indirect dispatch lost on {arch}")
        one, other = "AttributionReceiver::attribution_in_both", "AttributionOther::attribution_in_both"
        if calls("attribution_known") != {one} or not {one, other} <= calls("attribution_mixed"):
            raise SystemExit(f"--test: a receiver without a stated type should keep every candidate on {arch}")
        if any(not {one, other} <= calls(f"attribution_{form}") for form in ("let", "match", "nested")):
            raise SystemExit(f"--test: a rebound parameter should keep every candidate on {arch}")
        if "attribution_end" not in calls("attribution_range"):
            raise SystemExit(f"--test: the call at the end of a range is lost on {arch}")


def wrong_attribution(rows, right):
    caller, mounted = "crates/velc-mb/src/lib.rs", "crates/velc-mb/src/wide16_aarch64.rs"
    nested = '''
mod reviewer {
    mod wide16 { pub(super) fn review_helper() { loop {} } }
    fn review_call() { wide16::review_helper(); }
}
'''
    scan = "crates/velc-strtod/src/lib.rs"
    text = right.source.text[scan]
    if "fn decimal_guard(" not in text:
        # As in the outlined branch, a real conversion reaches the helper.
        head = re.search(r"(?m)^fn numeric\([^\n]+\{", text)[0]
        text = text.replace(head, head + "\n    let _ = decimal_guard();", 1) + "\nfn decimal_guard() -> bool { true }\n"
    quad = "crates/velc-quad/src/abi.rs"
    after = Everything(rows, changed={caller: right.source.text[caller] + nested,
                                     mounted: right.source.text[mounted] + "\npub(super) fn review_helper() {}\n",
                                     quad: right.source.text[quad] + "\nfn review_quad_neg(q: Q) -> Q { -q }\n",
                                     scan: text})
    unit = after.unit("mb", "aarch64")
    k, = unit.by_name["review_call"]
    if not {(caller, "reviewer::wide16::review_helper"), (mounted, "review_helper")} <= {
            (callee[0], after.function(callee)["path"]) for callee in unit.calls(k) if not isinstance(callee, str)}:
        raise SystemExit("--test: a root path mount displaced a nested function")

    def names(entry, arch):
        return {after.function(k)["path"] for _, k in after.closure(entry, arch)[1]}

    if {"<Q as Neg>::neg", "copysign", "binary!::$name"} & names("nanl", "aarch64"):
        raise SystemExit("--test: a NaN constant is not an operator call")
    quad_unit = after.unit("quad", "aarch64")
    negate, = quad_unit.by_name["review_quad_neg"]
    if not any(not isinstance(k, str) and after.function(k)["path"] == "<Q as Neg>::neg" for k in quad_unit.calls(negate)):
        raise SystemExit("--test: real quad negation lost")
    if "decimal_guard" in names("dlclose", "x86_64") or "decimal_guard" not in names("strtod", "x86_64"):
        raise SystemExit("--test: an empty printf method call cannot reach the scanf conversion")
    if kind(right.verdicts("mbsnrtowcs", "aarch64")[3]) != PARTLY:
        raise SystemExit("--test: Arm mbsnrtowcs needs direct C-entry termination evidence")


def wrong_decomposition(right):
    premises = {"H1", "I33", "U3"}
    if macro_words("Q::copysign, exponential::exp10, basic::modf, x.modf(), modf") != {
            "Q::copysign", "exponential::exp10", "basic::modf", "x", ".modf", "modf"}:
        raise SystemExit("--test: a macro operand lost its qualification")
    quad = "crates/velc-quad/src/"
    for entry, file, function in (("copysignl", "soft.rs", "Q::copysign"),
                                   ("exp10l", "exponential.rs", "exp10"), ("exp10l", "basic.rs", "modf"),
                                   ("lroundl", "soft.rs", "Q::to_i64")):
        nodes = {(k[0], right.function(k)["path"]) for _, k in right.closure(entry, "aarch64")[1]}
        if (quad + file, function) not in nodes:
            raise SystemExit(f"--test: {entry} lost its binary128 call of {function}")
    for (entry, arch), entries in sorted(right.entries.items()):
        if arch == "aarch64" and any(row["unit"] == "quad" for row in entries):
            if premises & set(right.verdicts(entry, arch)[4].split()):
                raise SystemExit(f"--test: {entry} took a scalar C premise through a macro operand")
    for arch in ledger.ARCHES:
        if not any(k[0] == "crates/velc-math/src/decomp.rs" and right.function(k)["path"] == "modf"
                   for _, k in right.closure("exp10", arch)[1]):
            raise SystemExit(f"--test: scalar exp10 lost its real C modf edge on {arch}")
    for entry in ("frexp", "frexpf", "modf", "modff"):
        for arch in ledger.ARCHES:
            expected = set() if entry.startswith("frexp") and arch == "aarch64" else {"I33", "U3"}
            if set(right.verdicts(entry, arch)[4].split()) & {"I33", "U3"} != expected:
                raise SystemExit(f"--test: wrong erased output right for {entry} on {arch}")
    # The logbase caller never exercises the decomposition operations covered by H2.
    doc = (ROOT / ASSUMPTIONS).read_text()
    h2, = (line for line in doc.splitlines() if line.startswith("| H2 |"))
    index = (ROOT / "tests/contracts/contracts.tsv").read_text().splitlines()
    notes = [line for line in index if line.startswith("crates/velc-math/src/decomp_sse.rs:fp_effect")]
    intended = {"tests/math-edges", "tests/decomp"}
    if len(notes) != 2 or any(set(re.findall(r"tests/[\w-]+", line)) != intended for line in [h2, *notes]):
        raise SystemExit("--test: H2 citations must exercise the decomposition effects")
    record = (ROOT / "docs/decisions/0132-decomposition-entries.md").read_text()
    if "ed1592700f7f4f5c4061b281383d7b7bd8a55428ac61a6a3f083d69cd56c310b" not in record or "step 113" in record:
        raise SystemExit("--test: record 0132 does not name the actual object-pair baseline")


def check_result_slice_premises(right):
    borrowed = "a64l ns_get16 ns_get32 ns_put16 ns_put32 __sched_cpucount wmemchr wmemcmp cfgetispeed cfgetospeed cfmakeraw __fmodeflags".split()
    descriptors = [f"{prefix}{stem}{suffix}" for stem in ("wctype", "wctrans")
                   for prefix, suffix in (("", ""), ("", "_l"), ("__", "_l"))]
    case = [f"{prefix}{stem}{suffix}" for stem in ("towlower", "towupper", "towctrans")
            for prefix, suffix in (("", ""), ("", "_l"), ("__", "_l"))]
    locale = "isalnum isalpha isblank iscntrl isdigit isgraph islower isprint ispunct isspace isupper isxdigit tolower toupper"
    locale = [f"{prefix}{name}_l" for name in locale.split() for prefix in ("", "__")]
    spawn = "posix_spawnattr_"
    attr_gets = [spawn + n for n in "init getflags getpgroup getsigdefault getsigmask".split()] + [
        "pthread_" + n for n in (
            "attr_getdetachstate attr_getinheritsched attr_getschedpolicy attr_getschedparam attr_getguardsize attr_getstacksize "
            "mutexattr_gettype mutexattr_getrobust mutexattr_getprotocol mutexattr_getpshared "
            "condattr_getclock condattr_getpshared barrierattr_getpshared"
        ).split()
    ]
    attr_sets = [spawn + n for n in "setflags setpgroup setsigdefault setsigmask".split()] + [
        "pthread_" + n for n in "mutexattr_settype mutexattr_setpshared condattr_setclock condattr_setpshared barrierattr_setpshared".split()
    ]
    wide_order = "wcscmp wcsncmp wcscoll wcscoll_l __wcscoll_l".split()
    for arch in ledger.ARCHES:
        for names, wanted in ((wide_order, "I14 O2 U3"), (borrowed + descriptors + attr_gets, "I1 U3"), (attr_sets, "I1"), (case, "O1"),
                              ("__signbit __signbitf finite finitef".split(), "H1"),
                              ("__freadable __fwritable __flbf".split(), "I29 U3"),
                              ("__fbufsize __fpending __freadahead".split(), "I31 U3"),
                              ("__freading __fwriting".split(), "I32 U3"),
                              ("__freadptr __freadptrinc __fseterr __fpurge fpurge".split(), "I37 U3"),
                              (locale + "htonl htons ntohl ntohs inet_lnaof inet_netof inet_makeaddr __fsetlocking".split() + [spawn + "destroy"], "-")):
            for name in names:
                _, safety, result, _, assumptions = right.verdicts(name, arch)
                if (safety, result, assumptions) != (PROVEN, PROVEN, wanted):
                    raise SystemExit(f"--test: {name} on {arch} needs full result and premises {wanted}, got {safety}; {result}; {assumptions}")
    for arch in ledger.ARCHES:
        _, safety, result, ends, assumptions = right.verdicts("bcmp", arch)
        need = {"I15", "V3", "V16"} | ({"I17"} if arch == "x86_64" else set())
        if kind(safety) != PARTLY or (result, ends) != (NATIVE, NATIVE) or not need <= set(assumptions.split()):
            raise SystemExit(f"--test: bcmp on {arch} lost its native forwarding scope")
        for name, premise in (("wcwidth", "-"), ("wcswidth", "I14 U3")):
            wanted = ("core", PROVEN, PROVEN, PROVEN, premise)
            if (got := right.verdicts(name, arch)) != wanted:
                raise SystemExit(f"--test: {name} on {arch}: expected {wanted}, got {got}")
        if right.verdicts("__fmodeflags", arch)[3] != PROVEN:
            raise SystemExit(f"--test: __fmodeflags on {arch} lost its checked scan measure")
        mask = "O4 U3 V1" if arch == "aarch64" else "U3 V2"
        for name in "strcmp strncmp strcoll strcoll_l __strcoll_l strverscmp".split():
            expected = "I14 O2 O3 U3" if name == "strverscmp" else f"I14 I16 O2 O3 {mask}"
            _, safety, result, _, assumptions = right.verdicts(name, arch)
            if (safety, result, assumptions) != (PROVEN, PROVEN, expected):
                raise SystemExit(f"--test: {name} on {arch} lacks its checked result or exact view premises")
        for name in NATIVE_ZERO_FORWARD:
            _, safety, result, ends, assumptions = right.verdicts(name, arch)
            if kind(safety) != PARTLY or (result, ends) != (NATIVE, NATIVE) or not {"I15", "V3", "V15"} <= set(assumptions.split()):
                raise SystemExit(f"--test: {name} on {arch} lost its native zeroing scope")
        for name in NATIVE_MEMORY:
            need = {"V3", "I14", "I16"} if name == "strlen" else {"V3", "I15"}
            if arch == "x86_64" and name in {"memcmp", "memcpy", "memmove"}:
                need.add("I17")
            _, safety, result, ends, assumptions = right.verdicts(name, arch)
            if (result, ends) != (NATIVE, NATIVE) or safety == NATIVE or not need <= set(assumptions.split()):
                raise SystemExit(f"--test: {name} on {arch} lacks its scoped native verdict or premises")
    for arch in ledger.ARCHES:
        for name in NATIVE_COPY_FORWARD:
            _, safety, result, ends, assumptions = right.verdicts(name, arch)
            need = {"I15", "V3", "V14"} | ({"I17"} if arch == "x86_64" else set())
            if kind(safety) != PARTLY or (result, ends) != (NATIVE, NATIVE) or not need <= set(assumptions.split()):
                raise SystemExit(f"--test: {name} on {arch} lost its native forwarding scope")
    for arch in ledger.ARCHES:
        for name in NATIVE_WIDE_TRANSFER:
            _, safety, result, ends, assumptions = right.verdicts(name, arch)
            need = {"I15", "V3", "V17"} | ({"I17"} if arch == "x86_64" else set())
            if kind(safety) != PARTLY or (result, ends) != (NATIVE, NATIVE) or not need <= set(assumptions.split()):
                raise SystemExit(f"--test: {name} on {arch} lost its native wide transfer scope")
    for name, premise in quad_leaf_termination.PREMISES.items():
        _, safety, result, ends, assumptions = right.verdicts(name, "aarch64")
        if safety == NATIVE or kind(result) not in (COMPLETE, LIMITS) or ends != NATIVE or premise not in assumptions.split():
            raise SystemExit(f"--test: {name} lost its termination-only native evidence")
        if premise in right.verdicts(name, "x86_64")[4].split():
            raise SystemExit(f"--test: {name} on x86-64 received the Arm leaf premise")
    for arch in ledger.ARCHES:
        for name in ("strstr", "strcasestr"):
            _, safety, result, _, used = right.verdicts(name, arch)
            need = {"I14", "O2", "O9", "U3"} | ({"V12"} if arch == "aarch64" else set())
            if (safety, result) != (PROVEN, PROVEN) or not need <= set(used.split()):
                raise SystemExit(f"--test: {name} on {arch} lacks the checked text-search result")
        for name in ("gmtime_r", "timegm"):
            _, safety, result, _, used = right.verdicts(name, arch)
            if (safety, result) != (PROVEN, PROVEN) or not {"I35", "U3", "A9", "O12"} <= set(used.split()):
                raise SystemExit(f"--test: {name} on {arch} lost its UTC entry and errno proof")
        _, safety, result, _, used = right.verdicts("strtok_r", arch)
        if (safety, result) != (PROVEN, PROVEN) or not {"I36", "U3", "O6"} <= set(used.split()):
            raise SystemExit(f"--test: strtok_r on {arch} lost its actual slot and delimiter frame")
        # C allows more callers of these two than their contracts admit.
        for name in ("strsep", "memmem"):
            _, safety, result, _, _ = right.verdicts(name, arch)
            if kind(safety) != PARTLY or kind(result) != PARTLY or "the contract" not in safety:
                raise SystemExit(f"--test: {name} on {arch} hides the callers that its contract leaves out")
        if right.verdicts("strtok", arch)[2] == PROVEN:
            raise SystemExit(f"--test: strtok on {arch} does not have a global-state proof")
        for name, extra in (("bsearch", set()), ("qsort", {"O10", "O11"})):
            _, safety, result, ends, used = right.verdicts(name, arch)
            if (safety, result) != (PROVEN, PROVEN) or kind(ends) != PARTLY or not (
                    extra | {"I18", "I19", "U3", "U8"}) <= set(used.split()):
                raise SystemExit(f"--test: {name} on {arch} lacks the conditional callback result")
        for name in ("memchr", "memrchr"):
            _, safety, result, _, used = right.verdicts(name, arch)
            need = {"I15", "I16", "O8", "O9", "V9" if arch == "aarch64" else "V6"}
            if (safety, result) != (PROVEN, PROVEN) or not need <= set(used.split()):
                raise SystemExit(f"--test: {name} on {arch} lacks the scoped key-search proof")
        if arch == "aarch64":
            for name in ("strrchr", "rindex"):
                _, safety, result, _, used = right.verdicts(name, arch)
                if (safety, result) != (PROVEN, PROVEN) or not {"I14", "V9"} <= set(used.split()):
                    raise SystemExit(f"--test: {name} lost its checked reverse-window result")
        need = {"V7", "V8"} if arch == "aarch64" else {"V6"}
        for name in ("strcat", "strncat", "strlcpy", "strlcat", "strcpy", "stpcpy"):
            _, safety, result, _, used = right.verdicts(name, arch)
            if (safety, result) != (PROVEN, PROVEN) or not need <= set(used.split()):
                raise SystemExit(f"--test: {name} on {arch} lacks the scoped copy-frame proof")
    for arch in ledger.ARCHES:
        need = {"I14", "O2", "O3", "O6", "U3", "V4"}
        if arch == "aarch64":
            need.update(("I16", "O7", "V7", "V8"))
        for name in ("strncpy", "stpncpy"):
            _, safety, result, _, used = right.verdicts(name, arch)
            if (safety, result) != (PROVEN, PROVEN) or not need <= set(used.split()):
                raise SystemExit(f"--test: {name} on {arch} lacks the exact copy and padding premises")
    for arch, tls in (("aarch64", "A9 E14 E16"), ("x86_64", "A9 E15")):
        for name in ("pathconf", "fpathconf"):
            _, safety, result, _, used = right.verdicts(name, arch)
            if (safety, result, used) != (PROVEN, PROVEN, tls + " U3"):
                raise SystemExit(f"--test: {name} on {arch} needs the framed errno proof and exact premises")
        for name in "strtol strtoll strtoimax strtoul strtoull strtoumax".split():
            for spelling in (name, f"__{name}_internal"):
                _, safety, result, _, used = right.verdicts(spelling, arch)
                if (safety, result, used) != (PROVEN, PROVEN, tls + " I1 U3"):
                    raise SystemExit(f"--test: {spelling} on {arch} needs the framed conversion proof and exact premises")
    for arch, wanted in (("aarch64", COMPLETE), ("x86_64", PROVEN)):
        if kind(right.verdicts("getsubopt", arch)[2]) != PARTLY:
            raise SystemExit(f"--test: getsubopt on {arch} must leave overlapping option and key bytes open")
        _, safety, result, term, assumptions = right.verdicts("rand_r", arch)
        if (safety, result, term, assumptions) != (PROVEN, wanted, PROVEN, "I1"):
            raise SystemExit(f"--test: rand_r on {arch} lost its checked result, termination or seed premise")
    for name in "fdim fdimf fmin fminf fmax fmaxf".split():
        _, safety, result, _, assumptions = right.verdicts(name, "x86_64")
        if assumptions != "H1" or (kind(safety), kind(result)) != (PARTLY, PARTLY):
            raise SystemExit(f"--test: {name} must name H1 without crediting its x86-64 C entry or hardware result")


def check_float_text_premises(right, rows):
    # Scan aliases are separate entries, not inferred from a single %Lf call.
    scan = "fscanf scanf sscanf vfscanf vscanf vsscanf fwscanf swscanf vfwscanf vswscanf vwscanf wscanf".split()
    ring = {"strtold", "strtold_l", "__strtold_l", "wcstold", *scan} | {"__isoc99_" + name for name in scan}
    hex_text = ring | set("atof strtod strtof strtod_l strtof_l __strtod_l __strtof_l wcstod wcstof".split())
    for name in hex_text:
        for arch in ledger.ARCHES:
            if (name, arch) not in right.entries:
                continue
            _, _, result, _, assumptions = right.verdicts(name, arch)
            expected = ({"M111", "H10"} if name in ring else {"H10"}) if arch == "x86_64" else set()
            if set(assumptions.split()) & {"M111", "H10"} != expected:
                raise SystemExit(f"--test: wrong floating-text premise scope for {name} on {arch}: {assumptions}")
            if arch == "aarch64" and ("x87" in result or "ring replacement" in result or "default ring" in result):
                raise SystemExit(f"--test: Arm result notes for {name} mention the x86-64 floating path: {result}")
    stripped = re.sub(r"(?m)^\| (?:M111|H10) \|.*\n", "", (ROOT / ASSUMPTIONS).read_text())
    if set(Everything(rows, assumptions=stripped).verdicts("strtold", "x86_64")[4].split()) & {"M111", "H10"}:
        raise SystemExit("--test: a floating-text premise survived removal of its assumption row")


def wrong():
    """What makes a function lose a verdict, and nothing else may keep it."""
    rows, integer = entries(), "crates/velc-integer/src/lib.rs"
    source, doc = (ROOT / integer).read_text(), (ROOT / ASSUMPTIONS).read_text()
    wrong_calls(rows, integer, source)

    def edit(right, bad):
        if source.count(right) != 1:
            raise SystemExit(f"--test: {right!r} is not there once")
        return {integer: source.replace(right, bad)}

    def verdict(name, at, arch="aarch64", **change):
        everything = Everything(change.pop("rows", rows), change.pop("whole", frozenset()), **change)
        return kind(everything.verdicts(name, arch)[at])
    right = Everything(rows)
    wrong_attribution(rows, right)
    wrong_decomposition(right)
    check_result_slice_premises(right)
    # Remove the entry loan alone; callback leaves still name I18 and the result may still name I19.
    loans = right.places["I18"]
    try:
        for name in ("bsearch", "qsort", "__qsort_r"):
            entry_loan = (name, "crates/velc-sort/src/lib.rs", "")
            if entry_loan not in loans:
                raise SystemExit(f"--test: missing I18 control premise for {name}")
            right.places["I18"] = loans - {entry_loan}
            right.named.cache_clear()
            for arch in ledger.ARCHES:
                try:
                    right.verdicts(name, arch)
                except SystemExit as failure:
                    if str(failure) != f"{name} on {arch}: {name} lacks I18 for its erased C arguments":
                        raise
                else:
                    raise SystemExit(f"--test: {name} on {arch} accepted a missing entry-local I18 loan")
    finally:
        right.places["I18"] = loans
        right.named.cache_clear()
    check_float_text_premises(right, rows)
    for arch in ledger.ARCHES:
        for name in ("fgetc", "exit", "fork", "bsearch"):
            if CALLBACK_SCOPE not in right.verdicts(name, arch)[4].split():
                raise SystemExit(f"--test: {name} needs the indirect call scope on {arch}")
        if CALLBACK_SCOPE in right.verdicts("abs", arch)[4].split():
            raise SystemExit(f"--test: direct abs acquired callback scope on {arch}")
    for name, at, want in (("abs", 1, PROVEN), ("abs", 2, PROVEN), ("abs", 3, PROVEN), ("getpid", 2, COMPLETE), ("close", 2, LIMITS),
                           ("__isalnum_l", 3, PROVEN), ("mbrtowc", 2, LIMITS), ("logb", 3, FORM), ("wait4", 3, PARTLY), ("quick_exit", 3, NONE), ("bsearch", 3, PARTLY), ("getlogin_r", 3, PARTLY),
                           ("swab", 1, PROVEN), ("environ", 1, NONE), ("exit", 3, NONE)):
        if kind(got := right.verdicts(name, "aarch64")[at]) != want:
            raise SystemExit(f"--test: {name} should be {want}, not {got}")
    for arch in ("aarch64", "x86_64"):
        for name, required in (("pthread_mutex_unlock", {"M6", "U3"}), ("mtx_unlock", {"M6", "U3"}),
                               ("pthread_mutex_destroy", {"C1", "U3"}), ("mtx_destroy", {"C1", "U3"})):
            if not required <= set(right.verdicts(name, arch)[4].split()):
                raise SystemExit(f"--test: {name} lost its erased argument assumptions on {arch}")
    # The borrowed exchange names the same numbers, so the unlock entries alone do not show a loss here.
    if gone := [n for n in ("M2", "M4", "M8") if ("swap_at", "crates/velc-wait/src/normal.rs", "") not in right.places[n]]:
        raise SystemExit(f"--test: the last exchange of a mutex is not in {' '.join(gone)}")
    for name in ("__gettextdomain", "gai_strerror"):
        if not right.verdicts(name, "x86_64")[1].startswith(f"{NOT}: {CODE}"):
            raise SystemExit(f"--test: {name} lost the assembly of the weak default")
    for arch in ("aarch64", "x86_64"):
        if not all(gap in right.verdicts("dladdr", arch)[1] for gap in (ENTRY, OTHER, TRUST)):
            raise SystemExit(f"--test: dladdr should name the gaps of every implementation on {arch}")
        domain = right.verdicts("__gettextdomain", arch)[1]
        if not domain.startswith(f"{NOT}: {CODE}") or ENTRY in domain or not all(
                gap in domain for gap in (TRUST, "messages", "published")):
            raise SystemExit(f"--test: __gettextdomain should name weak assembly and the strong entry's trusted loads on {arch}: {domain}")
    # `linked!` and a macro whose grammar the scanner does not know hide these two.
    for name, at, want in (("sem_init", 4, "E14"), ("sem_wait", 3, "a system call returns")):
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
    # The Arm vector helpers share names with the conversion drivers in the calling file.
    _, edges, _, _ = right.closure("mbsnrtowcs", "aarch64")
    callees = {(k[0], right.function(k)["path"]) for (_, caller), to in edges.items()
               if right.function(caller)["path"] == "run_inner" for _, k in to}
    for name in ("widen", "widen_part"):
        if ("crates/velc-mb/src/wide16_aarch64.rs", name) not in callees or ("crates/velc-mb/src/lib.rs", name) in callees:
            raise SystemExit(f"--test: run_inner does not resolve wide16::{name} to its declared module")
    for text, want in (("{ #[cfg(target_arch = \"x86_64\")] { a(1); } b(2) }", "{  b(2) }"), ("#[cfg(not(target_arch = \"aarch64\"))] let x = [a(1); 2]; b(x)", " b(x)"),
                       ("{ #[cfg(target_arch = \"x86_64\")] a(1) }", "{ }"), ("#[cfg(target_arch = \"aarch64\")] a(1); b(2)",) * 2,
                       ('if cfg!(target_arch = "x86_64") { x86() } else { arm() }', '{ arm() }'),
                       ('if cfg!(target_arch = "aarch64") { arm() } else { x86() }', '{ arm() }'),
                       ('if cfg!(target_arch = "x86_64") && !reverse { x86() }', '{}'),
                       ('if cfg!(target_arch = "aarch64") && !reverse { arm() }',) * 2,
                       ('stage!(if cfg!(target_arch = "x86_64") { x86() } else { arm() })',) * 2):
        if on(text, "aarch64") != want:
            raise SystemExit(f"--test: {text!r} becomes {on(text, 'aarch64')!r}")
    head = re.search(r"^.*\bfn abs\(.*$", source, re.M)[0]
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
    for arch in ledger.ARCHES:
        _, safety, result, termination, premises = right.verdicts("__cxa_finalize", arch)
        if (safety, result, termination, premises) != (PROVEN, NATIVE, PROVEN, "V13"):
            raise SystemExit(f"--test: __cxa_finalize on {arch} lost its native frame or verified return")
        for name in ("aio_error", "getpid", "thrd_yield"):
            if kind(right.verdicts(name, arch)[2]) != COMPLETE:
                raise SystemExit(f"--test: {name} lost its bounded result on {arch}")
        expected = COMPLETE if arch == "aarch64" else LIMITS
        if kind(right.verdicts("epoll_create", arch)[2]) != expected:
            raise SystemExit(f"--test: epoll_create needs {expected} on {arch}")
    saved_x86 = bounded.X86
    try:
        bounded.X86 = {unit: names for unit, names in saved_x86.items() if unit != "aio"}
        bounded.X86["thread_unit"] = " ".join(h for h in saved_x86["thread_unit"].split() if h != "c11_yield")
        right.harness_kinds.cache_clear()
        if (kind(right.verdicts("aio_error", "aarch64")[2]) != COMPLETE
                or kind(right.verdicts("aio_error", "x86_64")[2]) in (COMPLETE, LIMITS)):
            raise SystemExit("--test: an AArch64-only harness credited x86-64 aio_error")
        # Without its native harness the AArch64 call must not provide an x86-64 result.
        yield_kinds = tuple(kind(right.verdicts("thrd_yield", arch)[2]) for arch in ("aarch64", "x86_64"))
        if yield_kinds != (COMPLETE, NOT):
            raise SystemExit(f"--test: thrd_yield must have only the AArch64 verdict: {yield_kinds}")
    finally:
        bounded.X86 = saved_x86
        right.harness_kinds.cache_clear()
    if (kind(right.verdicts("creall", "aarch64")[2]) != COMPLETE
            or kind(right.verdicts("creall", "x86_64")[2]) in (COMPLETE, LIMITS)):
        raise SystemExit("--test: the AArch64 quad harness must not credit x86-64 creall")
    limited = {**bounded.COMPLETE, "rt": {"closing": "close"}}
    absent = {**bounded.COMPLETE, "aio": {"answers": "aio_error aio_return aio_read"}}
    saved = bounded.COMPLETE
    for what, table_, unit in (("a harness with a limit as complete", limited, "rt"), ("a function that the harness does not name", absent, "aio")):
        bounded.COMPLETE = table_
        refused(what, lambda: bounded.kinds(unit, "aarch64"))
    bounded.COMPLETE = saved
    marked = [{**r, "code names": "!system-call"} if r["function"] == "abs" else r for r in rows]
    refused("an object with a system call that the source does not show", lambda: verdict("abs", 3, rows=marked))
    padding = str(string_pad.SOURCE.relative_to(ROOT))
    for arch in ledger.ARCHES:
        for name in ("strcpy", "strlcat", "strlcpy"):
            ends = right.verdicts(name, arch)[3]
            if kind(ends) != FORM or "checked native bound: pad_at" not in ends:
                raise SystemExit(f"--test: {name} on {arch} lost its checked padding bound or gained a scope hold")
        if not right.verdicts("strncat", arch)[3].startswith(f"{PARTLY}: caller scope"):
            raise SystemExit(f"--test: strncat on {arch} is missing the shared-prefix scope hold")
    original_padding = right.source.text[padding]
    try:
        right.source.text[padding] = original_padding.replace('"subs {n}, {n}, #1"', '"subs {n}, {n}, #0"')
        if "a loop without a measure: pad_at" not in right.verdicts("strcpy", "aarch64")[3]:
            raise SystemExit("--test: a padding loop with a stalled count was credited")
    finally:
        right.source.text[padding] = original_padding
    original_places = right.places
    try:
        for number, missing in (("U3", "U3"), ("I14", "a caller-object premise (group I)")):
            stripped = re.sub(rf"(?m)^\| {number} \|.*$", lambda m: m[0].replace("`strcat`, ", ""), doc)
            _, right.places = places(stripped)
            right.named.cache_clear()
            for arch in ledger.ARCHES:
                try:
                    right.verdicts("strcat", arch)
                except SystemExit as err:
                    if str(err) != f"strcat on {arch}: strcat lacks {missing} for its erased C arguments":
                        raise
                else:
                    raise SystemExit(f"--test: accepted strcat without {number} on {arch}")
    finally:
        right.places = original_places
        right.named.cache_clear()
    print(f"{len(cases) + 1} wrong inputs lose the verdict, 5 are refused; bounded results stay on their targets")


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
