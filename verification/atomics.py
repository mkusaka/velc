#!/usr/bin/env python3
"""Check the source inventory of Rust atomic operations and wrapper call sites.

--rows prints source rows with blank annotations; it never overwrites the table.
"""
import argparse
import collections
import csv
import pathlib
import re
import sys

from writes import TYPE_ARGS, assembly_of, around, close

ROOT = pathlib.Path(__file__).resolve().parents[1]
TABLE = ROOT / "verification/atomics.tsv"
COLUMNS = ("source", "function", "word", "operation", "site", "order", "musl 1.2.6",
           "Verus invariant", "verus-tla model", "loom", "Shuttle", "GenMC", "herd7", "Miri", "Kani")
ORDERS = r"Relaxed|Acquire|Release|AcqRel|SeqCst"
ORDER = re.compile(rf"(?:\w+::)*({ORDERS})\Z")
ATOMIC = r"P?Atomic(?:[UI](?:8|16|32|64|128|size)|Bool|Ptr)"
OPS = r"load|store|swap|compare_exchange(?:_weak)?|compare_and_swap|fetch_\w+|try_update|update"
DIRECT = re.compile(rf"(?:(\.)|\b({ATOMIC})(?:::\s*<[^<>]+>)?\s*::\s*)({OPS})\s*\(")
FENCE = re.compile(r"\b(compiler_fence|fence)\s*\(")
ASM_ATOMIC = re.compile(r"(?:^|[;\n\"])[ \t]*(?:lock|(?:xchg|cmpxchg|xadd)\w*|[mls]fence|dmb|"
                        r"(?:ld(?:ar|apr|ax[pr]|x[pr]|apur)|st(?:lr|lx[pr]|x[pr]|lur))[bh]?|cas[palbh]*|swp[palbh]*|"
                        r"(?:ld|st)(?:add|clr|set|eor|smax|smin|umax|umin)[palbh]*)\b", re.I)
# For each wrapper: primitive, word argument, order arguments (or fixed orders).
WORD = {"exchange": ("compare_exchange", 0, 3, "Relaxed"),
        "exchange_weak": ("compare_exchange_weak", 0, 3, "Relaxed"),
        "swap": ("swap", 0, 2), "glance": ("load", 0, "Relaxed"),
        "observe": ("load", 0, "Acquire"), "recalled": ("load", 0, "Acquire")}
SEEN = {k: WORD[k] for k in ("exchange", "exchange_weak", "swap")}
SEEN.update(read=("load", 0, 1), write=("store", 0, 2), add_one=("fetch_add", 0, "SeqCst"),
            subtract_one=("fetch_sub", 0, 1), latest=("fetch_add", 0, "SeqCst"))
QUALIFIED = {"signed": WORD, "unsigned": WORD, "seen": SEEN,
             "owner": {"look": ("load", (0, ".held"), 1), "depth": ("load", (0, ".recurse"), 1),
                       "keep": ("store", (0, ".recurse"), 2), "waiting": ("load", (0, ".waiters"), "SeqCst"),
                       "give": ("swap", (0, ".held"), "SeqCst"), "settle": ("store", 0, "SeqCst"),
                       "leave_free": ("compare_exchange", (0, ".held"), "SeqCst", "SeqCst"),
                       "leave_plain": ("compare_exchange", (0, ".held"), "Release", "Relaxed"),
                       "spoil": ("store", (0, ".waiters"), "SeqCst")},
             "arch": {"pause": ("dmb ish (AArch64)", None, "full barrier")}}
LOCAL = {"velc-wait/src/cond.rs": {"store_at": ("store", 0, 2), "subtract_at": ("fetch_sub", 0, 1)},
         "velc-wait/src/normal.rs": {"swap_at": ("swap", 0, 1), "set_depth": ("store", 0, "Relaxed"),
                                    "pause": ("dmb ish (AArch64)", None, "full barrier"),
                                    "relax": ("dmb ish (AArch64)", None, "full barrier")},
         "velc-wait/src/robust.rs": {"mark_and_wait": ("compare_exchange", 0, "Release", "Relaxed"),
                                    "reset_depth": ("store", (0, ".recurse"), "SeqCst")},
         "velc-wait/src/standalone.rs": {"pause": ("dmb ish (AArch64)", None, "full barrier")},
         "velc-sem/src/standalone.rs": {"pause": ("dmb ish (AArch64)", None, "full barrier")}}
# Preserve offsets (including lines) when hiding comments and quoted strings.
NONCODE = re.compile(r'//[^\n]*|/\*.*?\*/|r(\#*)".*?"\1|"(?:\\.|[^"\\])*"|\'(?:\\.|[^\'\\\n])\'', re.S)


def clean(text):
    return NONCODE.sub(lambda m: re.sub(r"[^\n]", " ", m[0]), text)


def compact(text):
    return re.sub(r"\s+", "", text)


def arguments(text, start):
    end = close(text, start - 1) - 1
    args, at = [], start
    while at < end:
        item = re.search(r"[\[({,]", text[at:end])
        if item is None:
            break
        stop = at + item.start()
        if item[0] == ",":
            args.append(compact(text[start:stop]))
            start = at = stop + 1
        else:
            at = close(text, stop)
    if tail := compact(text[start:end]):
        args.append(tail)
    return args


def receiver(text, end):
    part = r"(?:[\w$]+|\d+)"
    at = end = len(text[:end].rstrip())
    while at:
        if text[at - 1] in ")]}":
            depth = 1
            at -= 1
            while depth and at:
                at -= 1
                depth += (text[at] in ")]}") - (text[at] in "([{")
            if text[at] == "{":
                break
        elif m := re.search(part + r"\Z", text[:at]):
            at = m.start()
        else:
            break
        # Field, index, or call on the left, not a preceding keyword/assignment.
        prefix = text[:at].rstrip()
        if prefix.endswith(".") and not prefix.endswith(".."):
            at = len(prefix[:-1].rstrip())
        elif text[at] in "([" and at and (text[at - 1].isalnum() or text[at - 1] in "_])"):
            continue
        else:
            break
    return compact(text[at:end])


def ordered(arg, head):
    if m := ORDER.fullmatch(arg):
        return m[1]
    # A few functions name their order before calling a primitive.
    if re.fullmatch(r"\w+", arg):
        binding = re.search(rf"\blet\s+{arg}\s*=\s*([\w:]+)\s*;", head)
        if binding and (m := ORDER.fullmatch(binding[1])):
            return m[1]
    return "$" + arg


def operations(path, text):
    text = clean(text)
    # 'read' and 'write' look like I/O. Only count these bare names when imported from seen.
    imports = set()
    for m in re.finditer(r"\buse\b[^;]*?\bseen::\{([^{}]*)\}", text):
        imports.update(x.strip() for x in m[1].split(","))
    bare = {**{n: SEEN[n] for n in imports & SEEN.keys()}, **LOCAL.get(path, {})}
    qualified = "|".join(f"{ns}::{name}" for ns, ops in QUALIFIED.items() for name in ops)
    wrap = re.compile(rf"(?<![\w.:])({qualified}|{'|'.join(bare) or '(?!)'}){TYPE_ARGS}\s*\(")
    candidates = [(m, "direct") for m in DIRECT.finditer(text)]
    candidates += [(m, "wrapper") for m in wrap.finditer(text)]
    candidates += [(m, "fence") for m in FENCE.finditer(text)
                   if re.search(r"\b(?:sync::atomic|compiler_fence)\b", text)]
    count = collections.Counter()
    for m, kind in sorted(candidates, key=lambda entry: entry[0].start()):
        if kind != "direct" and re.search(r"\bfn\s+\Z", text[:m.start()]):
            continue
        head = around(text, m.start())
        function = head[2] if head else "<item>"
        before = text[head.start() if head else 0:m.start()]
        args = arguments(text, m.end())
        if kind == "wrapper":
            ns, sep, name = m[1].partition("::")
            op, word_arg, *order_args = QUALIFIED[ns][name] if sep else bare[ns]
            if word_arg is None:
                word = "-"
            elif isinstance(word_arg, tuple):
                word = args[word_arg[0]].lstrip("&") + word_arg[1]
            else:
                word = args[word_arg].lstrip("&")
            order = [ordered(args[i], before) if isinstance(i, int) else i for i in order_args]
            op = f"{op} via {m[1]}"
        elif kind == "fence":
            op, word, order = m[1], "-", [ordered(args[0], before)]
        else:
            op = m[3]
            word = args.pop(0).lstrip("&") if m[2] else receiver(text, m.start())
            if op.startswith("compare_exchange") or op in ("fetch_update", "try_update", "update"):
                width = 2
            else:
                width = 1
            if args and args[0].startswith("Tracked("):
                order = ["SeqCst"] * width  # vstd PAtomic, including failed CAS
            else:
                pos = -3 if op in ("fetch_update", "try_update", "update") else -width
                order = [ordered(a, before) for a in args[pos:pos + width or None]]
                if not any(ORDER.fullmatch(o) or o == "$order" for o in order):
                    # I/O, pointer/memory models and slice operations use the same method names.
                    if not m[2] and op in ("load", "store", "swap", "update"):
                        continue
                    order = order or ["?"]
        key = (path, function, word, op)
        count[key] += 1
        yield (*key, str(count[key]), "/".join(order))


def inventory():
    crates = ROOT / "crates"
    for file in sorted(crates.glob("*/src/**/*")):
        if file.suffix not in (".rs", ".s", ".S"):
            continue
        path, text = file.relative_to(crates).as_posix(), file.read_text()
        # Do not silently miss a new handwritten atomic instruction or a new vstd macro.
        counts = collections.Counter()
        for fn, asm in assembly_of(path, text):
            for match in ASM_ATOMIC.finditer(asm):
                if asm[match.start():].strip() != "dmb ish":
                    raise ValueError(f"inventory needs an assembly rule for {path}:{fn}:{match[0]}")
                counts[fn] += 1
                yield path, fn, "-", "dmb ish (AArch64)", str(counts[fn]), "full barrier"
        if re.search(r"\batomic_with_ghost!", clean(text)):
            raise ValueError(f"inventory needs a rule for atomic_with_ghost! in {path}")
        if file.suffix == ".rs":
            yield from operations(path, text)


def differences(source, table):
    required = {row[:5]: row[5] for row in source}
    seen = set()
    for row in table:
        key = tuple(row[:5])
        label = ": ".join(key)
        if len(row) != len(COLUMNS):
            yield f"wrong number of columns: {label}"
        elif key in seen:
            yield f"duplicate: {label}"
        elif key not in required:
            yield f"stale: {label}"
        elif row[5] != required[key]:
            yield f"wrong order: {label}: listed {row[5]}, source {required[key]}"
        elif any(cell.startswith("results:bounded") for cell in row[:-1]):
            yield f"wrong column: {label}: a result of Kani"
        seen.add(key)
    for key in sorted(required.keys() - seen):
        yield "missing: " + ": ".join(key)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--rows", action="store_true")
    mode.add_argument("--wrong", action="store_true", help="check the missing, stale and changed-order controls")
    args = parser.parse_args()
    source = list(inventory())
    if args.rows:
        writer = csv.writer(sys.stdout, delimiter="\t", lineterminator="\n")
        writer.writerow(COLUMNS)
        writer.writerows((*row, *(["-"] * (len(COLUMNS) - len(row)))) for row in source)
        return 0
    with TABLE.open(newline="") as file:
        rows = csv.reader(file, delimiter="\t")
        if tuple(next(rows)) != COLUMNS:
            raise SystemExit("unexpected inventory columns")
        table = list(rows)
    if errors := list(differences(source, table)):
        raise SystemExit("\n".join(errors))
    print(f"{len(source)} atomic operation sites")
    if args.wrong:
        row = table[0]
        sample = "fn publish(flag: &AtomicU32) { flag.store(1, Ordering::Release); }\n"
        good = list(operations("sample.rs", sample))
        weakened = list(operations("sample.rs", sample.replace("Release", "Relaxed")))
        if (good != [("sample.rs", "publish", "flag", "store", "1", "Release")]
                or list(differences(weakened, [(*good[0], *row[6:])])) != [
                    "wrong order: sample.rs: publish: flag: store: 1: listed Release, source Relaxed"]):
            raise SystemExit("the source control did not detect a weakened release")
        for path, call, control, op in (
            ("velc-lock/src/sleeping.rs", "signed::swap::<Storage>(a, FREE, Ordering::Release,",
             "signed::swap::<Storage>(a, FREE, Ordering::Relaxed,", "swap via signed::swap"),
            ("velc-thread_sync_extra/src/standalone.rs", "unsigned::exchange(a, 1, 3, Relaxed,",
             "unsigned::exchange(a, 1, 3, Acquire,", "compare_exchange via unsigned::exchange"),
            ("velc-textdomain/src/standalone.rs", "DOMAIN.store(dest, Ordering::Release)",
             "DOMAIN.store(dest, Ordering::Relaxed)", "store"),
            ("velc-wait/src/normal.rs", "set_depth(&m.recurse, n)", "set_depth(&m.waiters, n)", "store via set_depth"),
            ("velc-wait/src/robust.rs", "mark_and_wait(&m.held, old, ts, 0, shared)",
             "mark_and_wait(&m.waiters, old, ts, 0, shared)", "compare_exchange via mark_and_wait"),
            ("velc-wait/src/robust.rs", "reset_depth(m, kind);", "", "store via reset_depth"),
            ("velc-wait/src/standalone.rs", "arch::pause();", "", "dmb ish (AArch64) via arch::pause"),
            ("velc-sem/src/standalone.rs", "arch::pause();", "", "dmb ish (AArch64) via arch::pause"),
        ):
            text = (ROOT / "crates" / path).read_text()
            if text.count(call) != 1:
                raise SystemExit(f"outdated wrapper control: {path}: {call}")
            changed = set(operations(path, text)) - set(operations(path, text.replace(call, control)))
            if len(changed) != 1 or next(iter(changed))[3] != op:
                raise SystemExit(f"wrapper control did not detect the changed site: {path}: {call}")
            print(f"refused: changed {op} in {path}")
        for wrong, why in ((table[1:], "missing"), ([row[:2] + ["no_such_word"] + row[3:], *table], "stale"),
                           ([row[:5] + ["wrong order"] + row[6:], *table[1:]], "wrong order"),
                           ([row[:-2] + ["results:bounded", "-"], *table[1:]], "wrong column")):
            errors = list(differences(source, wrong))
            if len(errors) != 1 or not errors[0].startswith(why + ":"):
                raise SystemExit(f"control {why} was not rejected for its stated reason: {errors}")
            print(f"refused: {errors[0]}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
