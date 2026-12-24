#!/usr/bin/env python3
"""Compare installed velc headers with pinned musl headers on AArch64 Linux.

Every header that musl installs (except bits/) is preprocessed by GCC in every
mode. The denominator is the set of public items that musl exposes, counted
once per (mode, header, kind, name):

  header       the header compiles on its own
  macro        presence and value (see `compare_macro`)
  declaration  functions, objects and typedefs with their canonical types
  constant     enumerators, with value and type
  layout       size, alignment and scalar class of types; offset, size and
               scalar class of members, including members reached by macros

Names that begin with two underscores (except __NR_*) and musl's include
guards are implementation details and never enter the denominator. Public
velc items that musl does not expose in the same mode are `extra`.
Declarations are read from GCC's preprocessor output by clang; all values and
layouts come from GCC. With --target, clang does both parts for another
architecture, such as x86_64-linux-musl, without running any code.
"""
import argparse
import collections
import concurrent.futures as futures
import functools
import hashlib
import json
import pathlib
import re
import struct
import subprocess
import sys
import tempfile

FEATURES = {
    "none": [], "posix": ["-D_POSIX_SOURCE"], "posix199506": ["-D_POSIX_C_SOURCE=199506L"],
    "posix2008": ["-D_POSIX_C_SOURCE=200809L"], "xopen700": ["-D_XOPEN_SOURCE=700"],
    "xopen600": ["-D_XOPEN_SOURCE=600"],
    "bsd": ["-D_BSD_SOURCE"], "default": ["-D_DEFAULT_SOURCE"], "gnu": ["-D_GNU_SOURCE"],
    "all": ["-D_ALL_SOURCE"], "lfs64": ["-D_LARGEFILE64_SOURCE"],
    "xopen+lfs64": ["-D_XOPEN_SOURCE=700", "-D_LARGEFILE64_SOURCE"],
}
MODES = {f"{std}-{name}": ("c", [f"-std={std}", *defs])
         for std in ("c99", "c11", "c17", "c23") for name, defs in FEATURES.items()}
MODES |= {std: ("c", [f"-std={std}"]) for std in ("c89", "gnu89", "gnu17", "gnu23")}
# G++ predefines _GNU_SOURCE.
MODES |= {f"{std}{name}": ("c++", [f"-std={std}", *defs]) for std in ("c++98", "c++17", "c++20")
          for name, defs in (("", []), ("-none", ["-U_GNU_SOURCE"]),
                             ("-posix2008", ["-U_GNU_SOURCE", "-D_POSIX_C_SOURCE=200809L"]))}
SAMPLES = (0, 1, 2, 7, 8, 63, 127, 128, 255, 256, 4095, 65535, 0x7fffffff)
TYPES = ("char", "signed char", "unsigned char", "short", "unsigned short", "int", "unsigned",
         "long", "unsigned long", "long long", "unsigned long long", "float", "double",
         "long double", "__int128", "unsigned __int128")
FLOATING = {12, 13, 14}
OTHER = 99
C_PRELUDE = "#define VT(...) _Generic((__VA_ARGS__)," + ",".join(
    f"{t}:{i}" for i, t in enumerate(TYPES, 1)) + f",default:{OTHER})\n#define VA _Alignof\n"
CXX_PRELUDE = f"template<class T>struct VTC{{enum{{v={OTHER}}};}};" + "".join(
    f"template<>struct VTC<{t}>{{enum{{v={i}}};}};" for i, t in enumerate(TYPES, 1)) + (
    "template<class T>struct VRR{typedef T t;};template<class T>struct VRR<T&>{typedef T t;};"
    "template<class T>struct VRR<const T>{typedef T t;};template<class T>struct VRR<const T&>{typedef T t;};\n"
    "#define VT(...) (VTC<VRR<__typeof__((__VA_ARGS__))>::t>::v)\n#define VA __alignof__\n")
# Before C++11 an unnamed enumeration cannot be a template argument.
CXX98_PRELUDE = f"char (&VTF(...))[{OTHER}];" + "".join(
    f"char (&VTF({t}))[{i}];" for i, t in enumerate(TYPES, 1)) + (
    "\n#define VT(...) sizeof(VTF((__VA_ARGS__)))\n#define VA __alignof__\n")
TARGET = []


def compiler(lang):
    return ["clang", *TARGET] if TARGET else ["gcc" if lang == "c" else "g++"]


def quiet():
    """Report every error at its line in the probe, not inside a macro."""
    return ["-ferror-limit=0", "-fno-caret-diagnostics", "-fmacro-backtrace-limit=1"] if TARGET else [
        "-ftrack-macro-expansion=0", "-fmax-errors=0"]


def section(obj):
    """Raw bytes of the probe section of a little-endian ELF64 object."""
    data = obj.read_bytes()
    start, = struct.unpack_from("<Q", data, 0x28)
    size, count, names = struct.unpack_from("<3H", data, 0x3A)
    # sh_name, sh_type, sh_flags, sh_addr, sh_offset, sh_size
    heads = [struct.unpack_from("<2I4Q", data, start + i * size) for i in range(count)]
    for head in heads:
        at = heads[names][4] + head[0]
        if data[at:data.index(b"\0", at)] == b".velcprobe":
            return data[head[4]:head[4] + head[5]]
    raise RuntimeError("no probe section")


IDENT = re.compile(r"[A-Za-z_]\w*\Z")
TOKEN = re.compile(r'"(?:\\.|[^"\\])*"|\'(?:\\.|[^\'\\])*\'|[A-Za-z_]\w*|\.?\d(?:[eEpP][+-]|[\w.])*|\S')


def reserved(name):
    return name.startswith("__") and not name.startswith("__NR_")


def guard(name):
    return bool(re.fullmatch(r"_\w*_H_?|_\w*_H_INCLUDED", name))


def call(command, text=None):
    return subprocess.run(command, input=text, text=True, capture_output=True,
                          env={"PATH": "/usr/bin:/bin", "LC_ALL": "C"})


class View:
    """One header in one mode, as exposed by one include tree."""

    def __init__(self, include, header, lang, flags):
        self.lang, self.header = lang, header
        self.base = [*compiler(lang), "-x", lang, *flags, "-nostdinc",
                     *(["-nostdinc++"] if lang == "c++" else []), "-isystem", str(include), "-w"]
        self.source = f"#include <{header}>\n"
        run = call([*self.base, "-fsyntax-only", "-"], self.source)
        self.ok, self.error = run.returncode == 0, run.stderr.strip().split("\n")[0]
        if not self.ok:
            return
        # -dD keeps the directives in GCC's output, so one run gives both the
        # declarations and the macros that are still defined at the end.
        output = call([*self.base, "-E", "-P", "-dD", "-"], self.source).stdout
        known = predefined(tuple(self.base))
        self.macros, text = {}, []
        for line in output.splitlines():
            if line.startswith("#define "):
                name, parameters, body = definition(line)
                self.macros[name] = parameters, body
            elif line.startswith("#undef "):
                self.macros.pop(line.split()[1], None)
            else:
                text.append(line)
        self.macros = {k: v for k, v in self.macros.items() if k not in known}
        self.text = "\n".join(text) + "\n"
        self.ast = declarations(self.text, lang, "c++98" if "-std=c++98" in flags else None)

    def probe(self, rows):
        """Evaluate rows of `width` constant expressions; drop invalid rows."""
        rows = dict(rows)
        if not rows:
            return {}
        width = len(next(iter(rows.values())))
        rows[None] = ("1",) * width  # Always valid, so its loss means that the probe itself is broken.
        found = self.probe_rows(rows, width)
        if found.pop(None, None) != (1,) * width:
            raise RuntimeError(f"probe prelude rejected: {self.header} {self.base}")
        return found

    def probe_rows(self, rows, width):
        prelude = self.source + "#include <stddef.h>\n" + (
            C_PRELUDE if self.lang == "c" else CXX98_PRELUDE if "-std=c++98" in self.base else CXX_PRELUDE)
        head = prelude + ("extern const unsigned long long R[];\n" if self.lang == "c" else "")
        head += ("const" if self.lang == "c" else "extern const") + \
            ' unsigned long long R[] __attribute__((section(".velcprobe"),used)) = {\n'
        first = head.count("\n") + 1
        while rows:
            names = list(rows)
            body = "".join(",".join(f"(unsigned long long)({e})" for e in rows[n]) + ",\n" for n in names)
            with tempfile.TemporaryDirectory() as tmp:
                obj = pathlib.Path(tmp, "p.o")
                run = call([*self.base, *quiet(), "-c", "-o", str(obj), "-"],
                           head + body + "0};\n")
                if run.returncode == 0:
                    data = section(obj)
                    values = struct.unpack(f"<{len(data) // 8}Q", data)
                    assert len(values) == width * len(names) + 1
                    return {n: values[i * width:(i + 1) * width] for i, n in enumerate(names)}
            bad = {int(m) - first for m in re.findall(r"^<stdin>:(\d+):\d+: error", run.stderr, re.M)}
            bad = {names[i] for i in bad if 0 <= i < len(names)}
            if not bad:
                # A parse error can hide its row. Isolate it by bisection.
                if len(names) == 1:
                    return {}
                half = len(names) // 2
                return {**self.probe_rows({n: rows[n] for n in names[:half]}, width),
                        **self.probe_rows({n: rows[n] for n in names[half:]}, width)}
            # GCC reports an undeclared name once, so this may take more rounds.
            rows = {n: rows[n] for n in names if n not in bad}
        return {}

    def expand(self, names):
        lines = "".join(f"@@{i}@@ {n}\n" for i, n in enumerate(names))
        out = call([*self.base, "-E", "-P", "-"], self.source + lines).stdout
        parts = re.split(r"@@\s*(\d+)\s*@@", out)
        return {names[int(i)]: unwrapped(tokens(t)) for i, t in zip(parts[1::2], parts[2::2])}


def tokens(text):
    found = TOKEN.findall(text)
    if found and all(t.startswith('"') for t in found):
        return ['"' + "".join(t[1:-1] for t in found) + '"']
    return found


def unwrapped(found):
    """Drop parentheses that enclose the whole expansion."""
    while len(found) > 2 and found[0] == "(" and found[-1] == ")":
        depth = 0
        for i, token in enumerate(found):
            depth += (token == "(") - (token == ")")
            if depth == 0 and i < len(found) - 1:
                return found
        found = found[1:-1]
    return found


def signature(macro):
    """Function-like macro with positional parameter names."""
    names = [p.strip() for p in macro[0].strip("()").split(",")]
    place = {n: f"#{i}" for i, n in enumerate(names)}
    return len(names), names[-1] == "...", unwrapped([place.get(t, t) for t in tokens(macro[1])])


def definition(line):
    m = re.match(r"#define (\w+)(\([^)]*\))?(?: (.*))?$", line)
    return m[1], m[2], m[3] or ""


@functools.lru_cache(None)
def predefined(base):
    out = call([*base, "-dM", "-E", "-"], "").stdout
    return frozenset(definition(line)[0] for line in out.splitlines())


def spelling(node):
    kind = node.get("type", {})
    name = kind.get("desugaredQualType", kind.get("qualType", ""))
    return re.sub(r"\((unnamed|anonymous)[^)]*\)", "(unnamed)", name)


def fields(record, prefix=""):
    """Yield (path, type, bitfield) for named members, through unnamed ones."""
    last = None
    for node in record.get("inner", []):
        if node["kind"] in ("RecordDecl", "CXXRecordDecl") and not node.get("isImplicit"):
            last = node
        elif node["kind"] == "FieldDecl":
            kind = node.get("type", {}).get("qualType", "")
            inline = last is not None and ("(unnamed" in kind or "(anonymous" in kind)
            if "name" not in node or node.get("isImplicit"):
                if last is not None:
                    yield from fields(last, prefix)
                continue
            path = prefix + node["name"]
            yield path, spelling(node), node.get("isBitfield", False)
            if inline and "[" not in kind:
                yield from fields(last, path + ".")


def canonical(shape, aliases):
    """Replace typedef names by their meaning; unnamed records keep theirs."""
    for _ in range(8):
        new = re.sub(r"\b(?:struct|union|enum) \w+|[A-Za-z_]\w*", lambda m: aliases.get(m[0], m[0]), shape)
        if new == shape:
            break
        shape = new
    return shape


def walk(nodes):
    for node in nodes:
        if node["kind"] == "LinkageSpecDecl":
            yield from walk(node.get("inner", []))
        else:
            yield node


CACHE = {}


def declarations(text, lang, dialect=None):
    dialect = dialect or ("c++17" if lang == "c++" else "gnu17")
    key = lang, dialect, hashlib.sha256(text.encode()).digest()
    if key in CACHE:
        return CACHE[key]
    run = call(["clang", *TARGET, "-x", lang, f"-std={dialect}", "-w", "-fsyntax-only",
                "-Xclang", "-ast-dump=json", "-"], text)
    if run.returncode:
        raise RuntimeError("clang rejected GCC preprocessor output: " + run.stderr[:300])
    decls, types, members, constants = {}, {}, {}, set()
    last = None
    for node in walk(json.loads(run.stdout).get("inner", [])):
        if node.get("isImplicit"):
            continue
        kind, name = node["kind"], node.get("name")
        if kind in ("FunctionDecl", "VarDecl"):
            traits = {a["kind"] for a in node.get("inner", []) if a["kind"].endswith("Attr")}
            shape = spelling(node)
            if traits & {"C11NoReturnAttr", "NoReturnAttr", "CXX11NoReturnAttr"} or "noreturn" in shape:
                shape = re.sub(r"\s*__attribute__\(\(noreturn\)\)", "", shape) + " noreturn"
            if "ReturnsTwiceAttr" in traits:
                shape += " returns_twice"
            if lang == "c++" and node.get("mangledName", name) != name:
                shape += " c++-linkage"
            decls.setdefault(name, f"{'function' if kind == 'FunctionDecl' else 'object'} {shape}")
            if traits & {"C11NoReturnAttr", "NoReturnAttr", "CXX11NoReturnAttr"} and "noreturn" not in decls[name]:
                decls[name] += " noreturn"
        elif kind in ("RecordDecl", "CXXRecordDecl"):
            last = node
            if name and node.get("completeDefinition"):
                spelled = f"{node.get('tagUsed', 'struct')} {name}"
                types[spelled] = "record"
                members[spelled] = {p: (t, b) for p, t, b in fields(node)}
            elif not name:
                members[None] = {p: (t, b) for p, t, b in fields(node)}
        elif kind == "EnumDecl":
            constants |= {c["name"] for c in node.get("inner", []) if c["kind"] == "EnumConstantDecl"}
            if name:
                types[f"enum {name}"] = "enum"
        elif kind in ("TypedefDecl", "TypeAliasDecl"):
            shape = spelling(node)
            types[name] = "typedef"
            decls[name] = f"typedef {shape}"
            if None in members:
                if last is not None and not last.get("name") and shape.split(" ")[-1] == name or "(unnamed)" in shape:
                    members[name] = members[None]
                    decls[name] = "typedef unnamed record"
                del members[None]
    members.pop(None, None)
    aliases = {}
    for name, shape in decls.items():
        target = shape.removeprefix("typedef ")
        if shape.startswith("typedef ") and target not in (name, "unnamed record") and not set(target) & set("(["):
            aliases[name] = f"({target})" if "*" in target else target
    decls = {n: canonical(t, {k: v for k, v in aliases.items() if k != n}) for n, t in decls.items()}
    members = {o: {p: (canonical(t, aliases), b) for p, (t, b) in m.items()} for o, m in members.items()}
    CACHE[key] = decls, types, members, constants
    return CACHE[key]


def public_members(view):
    """Map (type, public path) to its AST type, following accessor macros."""
    _, _, members, _ = view.ast
    result = {}
    for owner, paths in members.items():
        if reserved(owner.split(" ")[-1]):
            continue
        for path, info in paths.items():
            if not any(reserved(p) for p in path.split(".")):
                result[owner, path] = info
        roots = {p.split(".")[0] for p in paths}
        for name, (params, body) in view.macros.items():
            if params or reserved(name) or name in result:
                continue
            path = body
            for _ in range(6):
                head, dot, rest = path.partition(".")
                alias = view.macros.get(head)
                if not alias or alias[0] or head == alias[1]:
                    break
                path = alias[1] + dot + rest
            if re.fullmatch(r"[A-Za-z_][\w.\[\]]*", path) and re.split(r"[.\[]", path)[0] in roots:
                result.setdefault((owner, name), None)
    return result


def layouts(view, names, wanted):
    rows = {}
    declare = "((%s*)0)"
    for name in names:
        rows["type", name] = (f"sizeof({name})", f"VA({name})", f"VT(*{declare % name})")
    sizes = view.probe(rows)
    offsets = view.probe({("member", *key): (
        f"__builtin_offsetof({key[0]}, {key[1]})", f"sizeof(({declare % key[0]})->{key[1]})",
        f"VT(({declare % key[0]})->{key[1]})") for key in wanted})
    return {**sizes, **offsets}


def value_rows(view, names):
    """Integer and pointer constants: value, type, usable-in-#if."""
    kinds = view.probe({n: (f"VT({n})", f"sizeof({n})") for n in names})
    scalar = [n for n, k in kinds.items() if k[0] not in FLOATING]
    values = view.probe({n: (n,) for n in scalar})
    out = {n: ("integer", kinds[n][0], values[n][0]) for n in values}
    # Every floating value is exact in binary128, so compare its bytes there.
    floats = [n for n, k in kinds.items() if k[0] in FLOATING]
    if floats:
        ident = "const long double F[] __attribute__((section(\".velcprobe\"),used)) = {" + ",".join(floats) + "};\n"
        with tempfile.TemporaryDirectory() as tmp:
            obj = pathlib.Path(tmp, "f.o")
            run = call([*view.base, "-c", "-o", str(obj), "-"], view.source + ident)
            if run.returncode == 0:
                data = section(obj)
                out |= {n: ("floating", kinds[n][0], data[16 * i:16 * i + 16].hex()) for i, n in enumerate(floats)}
    return out


def usable_in_if(view, names):
    head = view.source
    first = head.count("\n") + 1
    body = "".join(f"#if ({n})\n#endif\n" for n in names)
    run = call([*view.base, *quiet(), "-E", "-P", "-"], head + body)
    bad = {(int(m) - first) // 2 for m in re.findall(r"^<stdin>:(\d+):\d+: error", run.stderr, re.M)}
    return {n for i, n in enumerate(names) if i not in bad}


def compare_macros(ref, own, record):
    names = [n for n in ref.macros if not reserved(n) and not guard(n)]
    both = []
    for name in names:
        if name in own.macros:
            both.append(name)
        else:
            replaced = name in own.ast[0] or name in own.ast[3]
            record("macro", name, "different" if replaced else "missing",
                   "macro-is-plain-declaration" if replaced else "macro-missing")
    plain, functional = [], []
    objects = [n for n in both if not ref.macros[n][0] and not own.macros[n][0]]
    a, b = ref.expand(objects), own.expand(objects)
    for name in both:
        x, y = ref.macros[name], own.macros[name]
        if bool(x[0]) != bool(y[0]):
            record("macro", name, "different", "macro-form", [x[0], y[0]])
        elif x[0]:
            if signature(x) == signature(y):
                record("macro", name, "match", "same-text")
            else:
                functional.append(name)
        elif a[name] == b[name]:
            record("macro", name, "match", "same-expansion")
        else:
            plain.append(name)
    if plain:
        # A member accessor is judged by the offset of what it names.
        accessors = {k[1] for k in public_members(ref)}
        values = [n for n in plain if n not in accessors]
        va, vb = value_rows(ref, values), value_rows(own, values)
        ia, ib = usable_in_if(ref, plain), usable_in_if(own, plain)
        for name in plain:
            if name in accessors:
                record("macro", name, "match", "accessor-checked-as-layout")
            elif name not in va or name not in vb:
                record("macro", name, "different", "macro-text-not-a-constant",
                       [" ".join(a[name]), " ".join(b[name])])
            elif va[name] != vb[name]:
                same = va[name][2] == vb[name][2]
                record("macro", name, "different", "macro-type" if same else "macro-value",
                       [list(va[name]), list(vb[name])])
            elif name in ia and name not in ib:
                record("macro", name, "different", "macro-not-usable-in-if")
            else:
                record("macro", name, "match", "same-value")
    rows = {}
    for name in functional:
        count = len([p for p in ref.macros[name][0].strip("()").split(",") if p.strip()])
        if count and count <= 3 and "..." not in ref.macros[name][0]:
            for i, sample in enumerate(SAMPLES):
                arguments = ",".join(str(SAMPLES[(i + 3 * j) % len(SAMPLES)]) for j in range(count))
                rows[name, sample] = (f"{name}({arguments})", f"VT({name}({arguments}))")
    ra, rb = ref.probe(rows), own.probe(rows)
    for name in functional:
        keys = [k for k in rows if k[0] == name]
        x, y = [ra.get(k) for k in keys], [rb.get(k) for k in keys]
        if keys and None not in x and x == y:
            record("macro", name, "match", "same-sampled-values")
        else:
            category = "function-macro-samples" if keys and None not in x and None not in y \
                else "function-macro-text-not-constant"
            record("macro", name, "different", category, [ref.macros[name][1], own.macros[name][1]])


def compare(ref, own, record, extra):
    compare_macros(ref, own, record)
    (rd, rt, _, rc), (od, ot, _, oc) = ref.ast, own.ast
    for name, shape in rd.items():
        if reserved(name):
            continue
        if name not in od:
            macro = name in own.macros
            record("declaration", name, "different" if macro else "missing",
                   "declaration-is-macro" if macro else "declaration-missing", [shape])
        elif shape != od[name]:
            record("declaration", name, "different", "declaration-type", [shape, od[name]])
        else:
            record("declaration", name, "match", "same-type")
    names = sorted(n for n in rc if not reserved(n))
    va, vb = value_rows(ref, names), value_rows(own, [n for n in names if n in oc or n in own.macros])
    for name in names:
        if name not in oc:
            macro = name in vb
            same = macro and va[name] == vb[name]
            record("constant", name, "different" if macro else "missing",
                   ("enumerator-is-macro-same-value" if same else "enumerator-value") if macro else "enumerator-missing")
        else:
            record("constant", name, "match" if va[name] == vb[name] else "different", "enumerator-value")
    types = [n for n in rt if not reserved(n.split(" ")[-1])]
    ref_members, own_members = public_members(ref), public_members(own)
    la = layouts(ref, types, ref_members)
    lb = layouts(own, [n for n in types if n in ot], [k for k in ref_members if k[0] in ot])
    for name in types:
        key = "type", name
        if name not in ot:
            record("layout", name, "missing", "type-missing")
        elif key not in la and key not in lb:
            record("layout", name, "match", "incomplete-in-both")
        else:
            same = la.get(key) == lb.get(key)
            record("layout", name, "match" if same else "different", "type-layout",
                   None if same else [la.get(key), lb.get(key)])
    for (owner, path), info in ref_members.items():
        key, label = ("member", owner, path), f"{owner}.{path}"
        if owner not in ot:
            record("layout", label, "missing", "member-of-missing-type")
            continue
        mine = own_members.get((owner, path))
        if key not in la:
            # Bit-fields have no offsetof; flexible arrays have no sizeof; an
            # accessor may go through a pointer. Compare types or expansions.
            same = info == mine if info else ref.expand([path]) == own.expand([path]) and key not in lb
            record("layout", label, "match" if same else "different", "member-without-offset", [info, mine])
        elif key not in lb:
            record("layout", label, "missing", "member-missing")
        elif la[key] != lb[key]:
            record("layout", label, "different", "member-layout", [la[key], lb[key]])
        elif info and mine and info[0] != mine[0]:
            record("layout", label, "different", "member-type", [info[0], mine[0]])
        else:
            record("layout", label, "match", "same-layout")
    known = set(ref.macros) | set(rd) | rc | {n.split(" ")[-1] for n in rt}
    for kind, names in (("macro", own.macros), ("declaration", od), ("constant", oc),
                        ("type", [n.split(" ")[-1] for n in ot if " " in n])):
        for name in names:
            if name in known:
                continue
            if name.startswith("VELC_"):
                category = "velc-guard"
            else:
                category = "reserved-name" if name.startswith("__") else f"public-{kind}"
            extra(kind, name, category)


def one_header(task):
    header, refdir, owndir = task
    rows, extras, seen = [], [], {}
    for mode, (lang, flags) in MODES.items():
        ref = View(refdir, header, lang, flags)
        if not ref.ok:
            rows.append((mode, "header", header, "excluded", "musl-does-not-compile", ref.error))
            continue
        if not (owndir / header).is_file():
            own = None
        else:
            own = View(owndir, header, lang, flags)
        if own is None or not own.ok:
            category = "header-missing" if own is None else "header-does-not-compile"
            rows.append((mode, "header", header, "missing" if own is None else "different", category,
                         None if own is None else own.error))
            record = lambda kind, name, *_: rows.append((mode, kind, name, "missing", category, None))
            for name in ref.macros:
                if not reserved(name) and not guard(name):
                    record("macro", name)
            for name in ref.ast[0]:
                if not reserved(name):
                    record("declaration", name)
            for name in ref.ast[3]:
                if not reserved(name):
                    record("constant", name)
            for name in ref.ast[1]:
                if not reserved(name.split(" ")[-1]):
                    record("layout", name)
            for owner, path in public_members(ref):
                record("layout", f"{owner}.{path}")
            continue
        rows.append((mode, "header", header, "match", "compiles", None))
        # C dialects often preprocess to the same text; compare it once.
        key = hashlib.sha256(repr((lang, ref.text, own.text, sorted(ref.macros.items()),
                                   sorted(own.macros.items()))).encode()).digest()
        if key not in seen:
            found, more = [], []
            compare(ref, own, lambda k, n, s, c, d=None: found.append((k, n, s, c, d)),
                    lambda k, n, c: more.append((k, n, c)))
            seen[key] = found, more
        found, more = seen[key]
        rows += [(mode, *r) for r in found]
        extras += [(mode, *r) for r in more]
    return header, rows, extras


def tree_digest(root):
    state = hashlib.sha256()
    for path in sorted(p for p in root.rglob("*") if p.suffix in (".h", ".py")):
        state.update(path.relative_to(root).as_posix().encode() + b"\0" + path.read_bytes())
    return state.hexdigest()


def main():
    cli = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    cli.add_argument("--musl", type=pathlib.Path, required=True, help="musl include directory")
    cli.add_argument("--velc", type=pathlib.Path, required=True, help="velc include directory")
    cli.add_argument("--out", type=pathlib.Path, required=True)
    cli.add_argument("--target", help="compare for this clang target instead of with the native GCC")
    cli.add_argument("--jobs", type=int, default=3)
    cli.add_argument("--shard", default="1/1", metavar="K/N",
                     help="compare every Nth header; the last missing shard prints the merged result")
    cli.add_argument("only", nargs="*")
    args = cli.parse_args()
    if args.target:
        TARGET.append(f"--target={args.target}")
    listing = lambda root: sorted(p.relative_to(root).as_posix() for p in root.rglob("*.h")
                                  if p.relative_to(root).parts[0] != "bits")
    headers = listing(args.musl)
    selected = [h for h in headers if not args.only or h in args.only]
    shard, shards = map(int, args.shard.split("/"))
    part = lambda k: args.out.with_name(f"{args.out.name}.{k}of{shards}")
    identity = str(args.target) + tree_digest(args.musl) + tree_digest(args.velc) + tree_digest(pathlib.Path(__file__).parent)
    mine = selected[shard - 1::shards]
    with futures.ProcessPoolExecutor(args.jobs) as pool:
        found = list(pool.map(one_header, [(h, args.musl, args.velc) for h in mine]))
    if shards > 1:
        part(shard).write_text(json.dumps([identity, found]))
        parts = [json.loads(part(k).read_text()) for k in range(1, shards + 1) if part(k).is_file()]
        ready = [r for i, r in parts if i == identity]
        if len(ready) != shards:
            print(f"shard {shard}/{shards}: {len(mine)} headers; {len(ready)} current shards")
            return 0
        found = [r for part_results in ready for r in part_results]
    results = sorted(found, key=lambda r: r[0])
    assert [r[0] for r in results] == selected
    status, by_kind = collections.Counter(), collections.defaultdict(collections.Counter)
    by_mode = collections.defaultdict(collections.Counter)
    categories, merged = collections.Counter(), {}
    unique = {}
    order = ("excluded", "match", "different", "missing")
    for header, rows, _ in results:
        for mode, kind, name, state, category, detail in rows:
            by_kind[kind][state] += 1
            by_mode[mode][state] += 1
            if state == "excluded":
                merged.setdefault((header, kind, name, state, category, None), []).append(mode)
                continue
            status[state] += 1
            old = unique.get((header, kind, name), "excluded")
            unique[header, kind, name] = max(old, state, key=order.index)
            if state != "match":
                categories[f"{kind}:{category}"] += 1
                merged.setdefault((header, kind, name, state, category, json.dumps(detail)), []).append(mode)
            else:
                categories[f"match:{category}"] += 1
    extra, extra_items = collections.Counter(), {}
    for header, _, rows in results:
        for mode, kind, name, category in rows:
            extra[category] += 1
            by_mode[mode][f"extra-{category}"] += 1
            extra_items.setdefault((header, kind, name, category), []).append(mode)
    summary = {
        "modes": list(MODES), "headers_in_musl": len(headers), "headers_compared": len(selected),
        "headers_missing": [h for h in headers if not (args.velc / h).is_file()],
        "headers_not_in_musl": sorted(set(listing(args.velc)) - set(headers)),
        "denominator": sum(status.values()), "counts": dict(status),
        "unique_denominator": len(unique), "unique_counts": dict(collections.Counter(unique.values())),
        "by_mode": {m: dict(by_mode[m]) for m in MODES},
        "by_kind": {k: dict(v) for k, v in by_kind.items()}, "categories": dict(sorted(categories.items())),
        "extra": dict(extra), "extra_unique": dict(collections.Counter(k[3] for k in extra_items)),
    }
    args.out.write_text(json.dumps({
        "summary": summary,
        "items": [dict(zip(("header", "kind", "name", "status", "category"), k[:5]),
                       detail=json.loads(k[5]) if k[5] else None, modes=v) for k, v in merged.items()],
        "extra": [dict(zip(("header", "kind", "name", "category"), k), modes=v) for k, v in extra_items.items()],
    }, indent=1) + "\n")
    print(json.dumps(summary, indent=1))
    return bool(status["different"] or status["missing"] or
                any(k.startswith("public-") for k in extra))


if __name__ == "__main__":
    sys.exit(main())
