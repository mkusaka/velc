#!/usr/bin/env python3
"""Small programs under the C11, RC11 and AArch64 memory models, all executions.

usage: litmus.py [--long]    seconds, or half an hour

What the proofs with several atomic words take for granted (M8 of
docs/assumptions.md) is that there is one order of all operations that agrees with
the order in each thread, with the order of the writes to each word, and has each
read after the write that it reads: `one_order` below. The kernel is in it, too: where it
compares a word or looks who sleeps, no later write to that word comes before. Loom cannot look for its
failure, since it never lets a load see a later store. This does, by listing every
execution of a program and dropping those that the model forbids.

The models are the published ones, cut down to atomic loads, stores and exchanges
without fences, dependencies or mixed sizes, and without the special rule for
operations that are SeqCst, which here are AcqRel:
  rc11   Lahav, Vafeiadis, Kang, Hur, Dreyer, "Repairing Sequential Consistency in
         C/C++11", PLDI 2017; herdtools7 herd/libdir/rc11.cat: coherence, atomicity,
         and no cycle of sb and rf.
  c11    the same without the last rule. ISO C has only a recommendation in its
         place, and neither rustc nor AArch64 keeps it for relaxed operations.
  arm    herdtools7 herd/libdir/aarch64.cat with aarch64hwreqs.cat: rfe, coe, fre and
         the parts of bob and aob for acquire, release and exchanges. An exchange is
         a pair LDAXR and STLXR here, which orders less than one CASAL or SWPAL.
  ldapr  the same with LDAPR for each load with an acquire.
  early  the same, and an exchange with an acquire may come before an earlier release
         of its thread. So it is with LDAPR in place of LDAXR, and ISO C allows it.
x86-64 orders everything here but a store before a later load, as arm does with
each load an acquire and each store a release.

An operation is (kind, word, order): R loads, W stores, X exchanges, C loads and says that it
found the present value. The value of a write is its own name, so no two writes are taken for
each other. Two steps are made of these, only for the models of AArch64:
  K      FUTEX_WAIT. Linux says that a waiter comes (an exchange on the line of the word, `~x`),
         has a full barrier, takes the lock of the line and compares the word (C). Who finds
         the waiter comes after its compare, by the lock. The step is ordered with all others
         of the thread.
  E      FUTEX_WAKE. Linux has a full barrier and then looks at the line (C). With
         `returns` its load comes also before later loads: the kernel branches on
         it and returns with ERET, which acts as an ISB.

No execution is left out because a contract of seen.rs would not hold in it. What
these require is proved for steps that are in one order, so it is no reason for one. Until
a review `broken` left out the executions in which a plain store follows a write that its
thread had not seen, and those in which a load without an acquire was no news.
"""
import itertools
import multiprocessing
import pathlib
import re
import sys

GETS, GIVES = ("acq", "sc"), ("rel", "sc")
START = -1
MACHINES = ("arm", "ldapr", "early", "returns")


def closure(pairs, n):
    """Reachability as bit masks. The first writes to the words are not in it."""
    out = [0] * n
    for a, b in pairs:
        out[a] |= 1 << b
    for k in range(n):
        for i in range(n):
            if out[i] >> k & 1:
                out[i] |= out[k]
    return out


def cyclic(pairs, n):
    return any(row >> i & 1 for i, row in enumerate(closure(pairs, n)))


class Program:
    def __init__(self, *threads):
        self.ops, self.thread, self.step, self.kinds, self.sure = [], [], [], [], []
        for t, body in enumerate(threads):
            for kind, word, order in body:
                parts = {"K": [("X", "~" + word, "sc"), ("R", word, "rlx")], "E": [("R", "~" + word, "rlx")],
                         "C": [("R", word, order)]}.get(kind, [(kind, word, order)])
                for part in parts:
                    self.ops.append(part)
                    self.thread.append(t)
                    self.step.append(len(self.kinds))
                    self.sure.append(kind in "KEC" and part[0] == "R")
                self.kinds.append(kind)
        self.n = len(self.ops)
        self.po = [(a, b) for a in range(self.n) for b in range(a + 1, self.n)
                   if self.thread[a] == self.thread[b] and self.step[a] < self.step[b]]
        self.words = sorted({w for _, w, _ in self.ops})
        self.writes = {w: [i for i, o in enumerate(self.ops) if o[1] == w and o[0] in "WX"] for w in self.words}
        self.reads = [i for i, o in enumerate(self.ops) if o[0] in "RX"]
        self.kept = {}

    def executions(self, awake=False):
        """Every (rf, mo) in which an exchange reads the write just before its own. With `awake`
        the kernel finds in no compare what an exchange with only an acquire replaced: that
        is 0, and no thread sleeps then."""
        for orders in itertools.product(*(itertools.permutations(self.writes[w]) for w in self.words)):
            place = {w: list(o) for w, o in zip(self.words, orders)}
            fixed, free, found = {}, [], []
            for r in self.reads:
                kind, word, _ = self.ops[r]
                before = [START] + place[word]
                if kind == "X":
                    fixed[r] = before[before.index(r) - 1]
                    continue
                if awake and self.kinds[self.step[r]] == "K":
                    before = [w for w, x in zip(before, place[word] + [None])
                              if x is None or self.ops[x][0] != "X" or self.ops[x][2] != "acq"]
                free.append(r)
                found.append(before)
            for choice in itertools.product(*found):
                yield {**fixed, **dict(zip(free, choice))}, place

    def relations(self, rf, place):
        mo = [p for order in place.values() for p in itertools.combinations(order, 2)]
        fr = []
        for r, w in rf.items():
            order = place[self.ops[r][1]]
            later = order[order.index(w) + 1:] if w != START else order
            fr += [(r, x) for x in later if x != r]
        return [(w, r) for r, w in rf.items() if w != START], mo, fr

    def hb(self, rf):
        """sb and sw. A release passes on through exchanges."""
        sw = []
        for r in self.reads:
            if self.ops[r][2] not in GETS:
                continue
            w = rf[r]
            while w != START:
                if self.ops[w][2] in GIVES:
                    sw.append((w, r))
                if self.ops[w][0] != "X":
                    break
                w = rf[w]
        return closure(self.po + sw, self.n)

    def allowed(self, model, rf, place):
        reads, mo, fr = self.relations(rf, place)
        if model in MACHINES:
            return self.arm(reads, mo, fr, model)
        hb = self.hb(rf)
        if any(row >> i & 1 for i, row in enumerate(hb)):
            return False
        eco = closure(reads + mo + fr, self.n)
        if any(hb[a] >> b & 1 and eco[b] >> a & 1 for a in range(self.n) for b in range(self.n)):
            return False
        return model == "c11" or not cyclic(self.po + reads, self.n)

    def order_kept(self, model):
        """What each thread keeps in order. An exchange is a load (2i) and a store (2i+1)."""
        ops, step = self.ops, self.step
        load, store = (lambda i: 2 * i), (lambda i: 2 * i + 1)
        parts = [[f(i) for f, k in ((load, "RX"), (store, "WX")) if o[0] in k] for i, o in enumerate(ops)]
        ob = [(load(i), store(i)) for i, o in enumerate(ops) if o[0] == "X"]
        ob += [(store(i), load(i + 1)) for i in range(self.n - 1) if step[i] == step[i + 1]]
        for a, b in self.po:
            (ka, _, oa), (kb, _, ob_) = ops[a], ops[b]
            if self.kinds[step[a]] == "K" or any(k in "KE" for k in self.kinds[step[a] + 1:step[b] + 1]):
                ob += itertools.product(parts[a], parts[b])
                continue
            if self.kinds[step[a]] == "E" and (kb in "WX" or model == "returns"):
                ob += [(load(a), e) for e in parts[b] if e % 2 or model == "returns"]
            if ka in "RX" and oa in GETS:
                ob += [(load(a), e) for e in parts[b]]
            if kb in "WX" and ob_ in GIVES:
                ob += [(e, store(b)) for e in parts[a]]
            waits = model in ("arm", "returns") or model == "ldapr" and kb == "X"
            if waits and ka in "WX" and oa in GIVES and kb in "RX" and ob_ in GETS:
                ob.append((store(a), load(b)))
        return ob

    def arm(self, reads, mo, fr, model="arm"):
        ops, thread = self.ops, self.thread
        inner = [(a, b) for a, b in self.po if ops[a][1] == ops[b][1]]
        if cyclic(inner + reads + mo + fr, self.n):
            return False
        if model not in self.kept:
            self.kept[model] = self.order_kept(model)
        load, store = (lambda i: 2 * i), (lambda i: 2 * i + 1)
        outer = [(store(a), load(b)) for a, b in reads if thread[a] != thread[b]]
        outer += [(store(a), load(b)) for a, b in reads
                  if thread[a] == thread[b] and ops[a][0] == "X" and ops[b][2] in GETS]
        outer += [(store(a), store(b)) for a, b in mo if thread[a] != thread[b]]
        outer += [(load(a), store(b)) for a, b in fr if thread[a] != thread[b]]
        # The lock of the line.
        outer += [(load(a + 1), load(b)) for a, b in reads + mo if ops[a][1][0] == "~"]
        return not cyclic(self.kept[model] + outer, 2 * self.n)

    def one_order(self, rf, place):
        reads, mo, fr = self.relations(rf, place)
        edges = self.po + reads + mo + [(r, x) for r, x in fr if self.sure[r]]
        return not cyclic([(self.step[a], self.step[b]) for a, b in edges], len(self.kinds))


def keeps(body, relaxed=False, loads=True, plain=False, crossed=False):
    """What the contracts of seen.rs ask of a thread: a write releases, or it is an exchange
    with an acquire while no other word is adrift. A load without an acquire sets its word
    adrift until the next write with a release. That such an exchange finds a 0 is `awake`
    above. Each option leaves one part out."""
    adrift = set()
    for kind, word, order in body:
        if kind == "R" and order not in GETS and loads:
            adrift.add(word)
        if kind in "KEC" or kind == "R":
            continue
        if order in GIVES:
            adrift = set()
        elif kind == "W":
            if not plain:
                return False
        elif order not in GETS and not relaxed or adrift - {word} and not crossed:
            return False
        else:
            adrift -= {word}
    return True


def without(**part):
    return lambda body: keeps(body, **part)


def anything(body):
    return True


def strongest(body):
    return all(kind in "KE" or order == "sc" for kind, _, order in body)


def broken(program, model, awake=False):
    """An execution that the model allows and that no single order explains."""
    for rf, place in program.executions(awake):
        if not program.one_order(rf, place) and program.allowed(model, rf, place):
            return rf, place
    return None


def outcome(program, model, wanted):
    """Is there an allowed execution in which these reads read these writes?"""
    return any(all(rf[r] == w for r, w in wanted.items()) and program.allowed(model, rf, place)
               for rf, place in program.executions())


def R(w, o="rlx"): return ("R", w, o)
def W(w, o="rlx"): return ("W", w, o)
def X(w, o="rlx"): return ("X", w, o)
def K(w): return ("K", w, "sc")
def C(w, o="sc"): return ("C", w, o)


# Name, threads, what the reads see, and whether c11, rc11 and arm allow it.
LITMUS = [
    ("message passing", ([W("d"), W("f", "rel")], [R("f", "acq"), R("d")]), {2: 1, 3: START}, (0, 0, 0)),
    ("message passing, relaxed store", ([W("d"), W("f")], [R("f", "acq"), R("d")]), {2: 1, 3: START}, (1, 1, 1)),
    ("message passing, relaxed load", ([W("d"), W("f", "rel")], [R("f"), R("d")]), {2: 1, 3: START}, (1, 1, 1)),
    ("message passing through an exchange", ([W("d"), W("f", "rel")], [X("f")], [R("f", "acq"), R("d")]),
     {2: 1, 3: 2, 4: START}, (0, 0, 0)),
    ("store buffering", ([W("x", "rel"), R("y", "acq")], [W("y", "rel"), R("x", "acq")]), {1: START, 3: START}, (1, 1, 0)),
    ("store buffering, relaxed", ([W("x"), R("y")], [W("y"), R("x")]), {1: START, 3: START}, (1, 1, 1)),
    ("load buffering", ([R("x"), W("y")], [R("y"), W("x")]), {0: 3, 2: 1}, (1, 0, 1)),
    ("load buffering, one side", ([R("x", "acq"), W("y")], [R("y"), W("x", "rel")]), {0: 3, 2: 1}, (0, 0, 0)),
    ("coherence of two loads", ([W("x")], [R("x"), R("x")]), {1: 0, 2: START}, (0, 0, 0)),
    ("coherence, own write", ([W("x"), R("x")],), {1: START}, (0, 0, 0)),
]
# The middle reader's acquire-only RMW does not itself release. An overlapping
# reader must nevertheless see the writer's release through that RMW. The same
# release-sequence rule covers an earlier reader's release before a later writer.
for middle in ("acq", "rel"):
    for release, acquire, stale in (("rel", "acq", 0), ("rlx", "acq", 1), ("rel", "rlx", 1)):
        chain = ([W("data"), X("lock", release)], [X("lock", middle)], [X("lock", acquire), R("data")])
        reads = {1: START, 2: 1, 3: 2}
        name = f"rw release sequence {release}/{middle}/{acquire}"
        LITMUS += [(f"{name}, current", chain, {**reads, 4: 0}, (1, 1, 1)),
                   (f"{name}, stale", chain, {**reads, 4: START}, (stale,) * 3)]
# A foreign store breaks the C11 release sequence. Arm still orders these
# two particular writes by external coherence; do not rely on that in C11.
LITMUS.append(("rw release sequence broken by a foreign store",
               ([W("data"), X("lock", "rel")], [R("lock"), W("lock")], [X("lock", "acq"), R("data")]),
               {1: START, 2: 1, 4: 3, 5: START}, (1, 1, 0)))
# The end of a thread reads the table of the keys without the lock (take in velc-thread/src/keys.rs).
# The orders below are the ones written there, so that a weaker one there fails here.
KEYS = (pathlib.Path(__file__).resolve().parents[2] / "crates/velc-thread/src/keys.rs").read_text()


def shipped(function, operation, source=KEYS):
    # Read only the simple, direct atomic methods used by this model. A more
    # complex body needs review rather than a guess about its operations.
    def mask(m):
        text = m[0]
        if text.startswith("/*") and "/*" in text[2:]:
            raise ValueError("nested Rust block comment")
        return " " + "\n" * text.count("\n") if text.startswith(("//", "/*")) else '""'

    code = re.sub(r'//[^\n]*|/\*.*?\*/|r(?P<hash>\#*)".*?"(?P=hash)|"(?:\\.|[^"\\])*"', mask, source, flags=re.S)
    heads = list(re.finditer(rf"^[ \t]*fn\s+{re.escape(function)}\b", code, re.M))
    body = re.match(r"\([^{};\n]*\)[^{};\n]*\{([^{}]*)\}", code[heads[0].end():]) if len(heads) == 1 else None
    if body is None:
        raise ValueError(f"keys.rs: expected one flat body for {function}")
    orders = {"Relaxed": "rlx", "Acquire": "acq", "Release": "rel", "AcqRel": "sc", "SeqCst": "sc"}
    found = []
    for statement in body[1].strip().removesuffix(";").split(";"):
        call = re.fullmatch(r"\s*self\.\w+\.(\w+)\(\s*(?:[\w:]+(?:\(\))?\s*,\s*)*(\w+)\s*,?\s*\)\s*", statement)
        if call is None or call[2] not in orders:
            raise ValueError(f"keys.rs: cannot read a direct atomic order in {function}: {statement.strip()}")
        if call[1] == operation:
            found.append(orders[call[2]])
    if len(found) != 1:
        raise ValueError(f"keys.rs: expected one {operation} in {function}, found {len(found)}")
    return found[0]


def check_shipped():
    def read(body):
        return shipped("empty", "swap", f"fn empty(&self) {{ {body} }}\n"
                       "fn marked(&self) { self.0.swap(0, Acquire) }")

    if read("self.0.swap(ptr::null_mut(), Relaxed) /* self.0.swap(0, Acquire) */") != "rlx":
        raise SystemExit("FAIL order reader: did not read Relaxed in empty")
    for wrong in ("helper(self)", "self.0.load(Relaxed)", "self.0.swap(0, Unknown)",
                  "self.0.swap(0, Relaxed); self.0.swap(0, Acquire)", "/* self.0.swap(0, Acquire) */"):
        try:
            read(wrong)
        except ValueError:
            continue
        raise SystemExit(f"FAIL order reader: accepted {wrong}")
    print("ok   order reader: local, unique, known orders only")


ENDING = {"deletions": shipped("deletions", "load"), "function": shipped("function", "load"),
          "empty": shipped("empty", "swap"), "open": shipped("open", "store"), "close": shipped("close", "fetch_add")}


def ending(o):
    look, call = R("deleted", o["deletions"]), R("dtor", o["function"])
    empty = X("slot", o["empty"])
    # A thread that has the lock deletes the key and makes it again, while another one ends
    # with a value of the old key. Wrong: it takes that value with the new function, and no
    # deletion is between its two looks.
    remade = ([W("slot"), W("dtor"), X("deleted", o["close"]), W("dtor", o["open"])], [look, call, empty, look])
    yield "new function for an old value", remade, {4: START, 5: 3, 6: START, 7: START}
    # A handler of the ending thread sets a value of the new key after the function was read,
    # and the thread takes it with the old one. The handler is in the order of its thread, so
    # the processor needs no order for this; the compiler must not look again before the
    # exchange. The models have no handlers: here it is a thread of its own, which releases
    # its store, and the acquire of the exchange stands for its return.
    late = ([X("deleted", o["close"]), W("made", "rel")], [R("made", "acq"), W("slot", "rel")], [look, call, empty, look])
    yield "old function for a handler's value", late, {2: 1, 4: START, 5: START, 6: 3, 7: START}


for name, threads, wanted in ending(ENDING):
    LITMUS.append((f"end of a thread, no {name}", threads, wanted, (0, 0, 0)))
for part, name in (("function", "new function for an old value"), ("open", "new function for an old value"),
                   ("empty", "old function for a handler's value")):
    LITMUS += [(f"end of a thread, {part} relaxed: {name}", threads, wanted, (1, 1, 1))
               for found, threads, wanted in ending({**ENDING, part: "rlx"}) if found == name]
LAST_OWNER_ORDERS = (("rel", "acq", False), ("rlx", "acq", True), ("rel", "rlx", True))
LOCK_READS_FROM = {1: START, 2: 1, 4: 2, 5: 4}


# Two successive owners both write data; the third reads the second owner's
# unlock. This checks event identity, not just an unlock value: both unlocks
# would put the same value in the real lock word. The payload is modeled by
# relaxed atomics so stale observations are defined even in the wrong versions.
def lock_handoff(release, acquire):
    return Program([W("data"), X("lock", "rel")],
                   [X("lock", "acq"), W("data"), X("lock", release)],
                   [X("lock", acquire), R("data")])


# Name, threads, and whether each model allows an execution without one order.
ORDER = [
    ("the pair of word.rs", ([X("x"), X("y")], [X("y"), X("x")]), (1, 0, 1)),
    ("the same with releases first", ([X("x", "rel"), X("y")], [X("y", "rel"), X("x")]), (1, 0, 1)),
    ("the same with acquires", ([X("x", "acq"), X("y")], [X("y", "acq"), X("x")]), (1, 0, 0)),
    ("the same with a release and an acquire", ([X("x", "sc"), X("y", "sc")], [X("y", "sc"), X("x", "sc")]), (0, 0, 0)),
    ("three threads, each pair in order", ([X("x", "acq"), X("y")], [X("y"), X("z", "rel")], [X("z"), X("x", "rel")]), (1, 0, 0)),
    ("only loads before the stores", ([R("x"), X("y")], [R("y"), X("x")]), (1, 0, 1)),
]


# A thread stores to x and then tells it by y. Another one takes that and exchanges x.
# Name, the two steps of the first thread, and whether the exchange may find the old value
# on AArch64. `keeps` lets the first thread do none of those that may.
HANDED = [("x %s, y %s %s" % (first, {"X": "exchange", "W": "store"}[kind], second), [W("x", first), (kind, "y", second)], old)
          for first, kind, second, old in (
              ("rlx", "X", "rlx", 1), ("rlx", "X", "acq", 1), ("rlx", "W", "rlx", 1), ("rlx", "X", "rel", 0), ("rlx", "W", "rel", 0),
              ("rel", "X", "rlx", 1), ("rel", "X", "acq", 0), ("rel", "W", "rlx", 1), ("rel", "X", "rel", 0), ("rel", "W", "rel", 0))]
# The first load finds the old value, so the thread knows it. The second one finds a store
# that comes after the exchange of this thread.
KNOWN = ([R("x", "acq"), R("x"), X("y", "acq")], [R("y", "acq"), W("x", "rel")])
# The exchange of y with an acquire takes the store before it, which the others see late.
BUFFERED = ([W("y"), X("y", "acq"), X("x", "acq")], [R("x", "acq"), W("y", "rel")])
# A thread exchanges x and then y. Another one finds the new y and asks the kernel to
# sleep while x has its first value. The orders, and whether it may sleep.
SLEPT = [("acq", "rlx", 1), ("acq", "acq", 1), ("sc", "rlx", 1), ("sc", "acq", 0), ("acq", "rel", 0), ("rel", "acq", 0),
         ("rel", "rlx", 1), ("rel", "rel", 0)]


WEAKER = {"rlx": (), "acq": ("rlx",), "rel": ("rlx",), "sc": ("acq", "rel")}


def bodies(length, words, kinds, rule, awake):
    """What one thread may do by this rule. Only the weakest: a stronger order never
    allows an execution that a weaker one forbids. With `awake` an exchange with an acquire
    is not weaker than one that also releases, since it finds only a 0."""
    orders = {"R": ("rlx", "acq"), "W": ("rlx", "rel"), "X": WEAKER, "K": ("sc",), "E": ("sc",), "C": ("sc",)}
    ops = [(k, w, o) for k in kinds for w in words for o in orders[k]]
    good = {b: None for b in itertools.product(ops, repeat=length) if rule(b)}
    return [b for b in good if not any(
        b[:i] + ((k, w, o),) + b[i + 1:] in good for i, (k, w, was) in enumerate(b) if k in "RWX"
        for o in WEAKER[was] if not (awake and k == "X" and o == "acq"))]


def named(program, words):
    """The same for all names of the words and all orders of the threads."""
    return min(tuple(sorted(tuple((k, to[w], o) for k, w, o in b) for b in program))
               for to in (dict(zip(words, p)) for p in itertools.permutations(words)))


def share(job):
    part, (threads, length, words, kinds), rule, model, awake = job
    count = 0
    each = sorted(bodies(length, words, kinds, RULES[rule], awake))
    for i, program in enumerate(itertools.combinations_with_replacement(each, threads)):
        if i % PARTS != part or program != named(program, words):
            continue
        count += 1
        if broken(Program(*program), model, awake):
            return count, program
    return count, None


def search(pool, shape, rule, model, awake):
    """Programs that keep the rule, and one with an execution that no single
    order explains."""
    found = pool.map(share, [(part, shape, rule, model, awake) for part in range(PARTS)], 1)
    return sum(n for n, _ in found), next((p for _, p in found if p), None)


PARTS = 64
RULES = {
    "the rule": keeps,
    "relaxed exchanges": without(relaxed=True),
    "loads left out": without(loads=False),
    "relaxed stores": without(plain=True),
    "an acquire with a word adrift": without(crossed=True),
    "no rule": anything,
    "all SeqCst": strongest,
}
# Rule, model, whether an exchange with only an acquire finds a 0, shapes (threads, operations in
# each, words, kinds), more of them for --long, and whether there is a program that breaks.
SEARCHES = [
    ("the rule", "arm", True, [(2, 2, "xy", "RWXKE"), (2, 3, "xy", "XK")],
     [(2, 3, "xy", "RWXKE"), (3, 2, "xyz", "RWXKE"), (2, 3, "xyz", "XK"), (4, 2, "xy", "XK")], False),
    ("the rule", "ldapr", True, [(2, 2, "xy", "RWXKE")], [(2, 3, "xy", "RWXKE")], False),
    ("the rule", "early", True, [(2, 2, "xy", "RWXKE")], [], True),
    ("the rule", "arm", False, [(2, 2, "xy", "XK")], [], True),
    ("relaxed exchanges", "arm", True, [(2, 2, "xy", "RX")], [], True),
    ("loads left out", "arm", True, [(2, 2, "xy", "RX")], [], True),
    ("relaxed stores", "arm", True, [(2, 2, "xy", "RWX")], [], True),
    ("an acquire with a word adrift", "arm", True, [(2, 2, "xy", "RX")], [], True),
    # Objects with one word need no rule.
    ("no rule", "arm", False, [(2, 2, "x", "RWXKE")], [(2, 3, "x", "RWXKE"), (3, 2, "x", "RWXKE")], False),
    # The semaphore, whose loads say that they found the present value.
    ("all SeqCst", "returns", False, [(2, 2, "xy", "CXKE")], [(2, 3, "xy", "CXKE"), (3, 2, "xy", "CXKE")], False),
    ("all SeqCst", "ldapr", False, [(2, 2, "xy", "CXKE")], [], True),
]


def main():
    check_shipped()
    failed = 0
    models = ("c11", "rc11", "arm")
    for name, threads, wanted, right in LITMUS:
        got = tuple(int(outcome(Program(*threads), m, wanted)) for m in models)
        failed += got != right
        print("ok  " if got == right else "FAIL", name, dict(zip(models, got)))
    for release, acquire, stale in LAST_OWNER_ORDERS:
        program = lock_handoff(release, acquire)
        # Positive observation keeps the stale-value check from passing if the
        # model accidentally refuses the lock's entire reads-from pattern.
        for m in models:
            latest = outcome(program, m, {**LOCK_READS_FROM, 6: 3})
            older = outcome(program, m, {**LOCK_READS_FROM, 6: 0})
            initial = outcome(program, m, {**LOCK_READS_FROM, 6: START})
            good = latest and older == stale and (stale or not initial)
            failed += not good
            print("ok  " if good else "FAIL",
                  f"last owner ({release}/{acquire}, {m}): latest={latest}, stale={older}, initial={initial}")
    for name, threads, right in ORDER:
        got = tuple(int(broken(Program(*threads), m) is not None) for m in models)
        failed += got != right
        print("ok  " if got == right else "FAIL", "no single order:", name, dict(zip(models, got)))
    taker = [X("y", "acq"), X("x", "sc")]
    for name, giver, old in HANDED:
        program = Program(giver, taker)
        got, kept = int(outcome(program, "arm", {2: 1, 3: START})), int(keeps(giver))
        good = got == old and not (old and kept) and (kept or old or giver[0][2] == "rlx")
        failed += not good
        print("ok  " if good else "FAIL", "handed over by", name, {"old value": got, "allowed": kept})
    for name, threads, part in (("a load of a known value is late", KNOWN, "loads"), ("an acquire of an own store", BUFFERED, "plain")):
        got = [broken(Program(*threads), "arm") is not None, all(keeps(b, **{part: part == "plain"}) for b in threads),
               all(map(keeps, threads))]
        failed += got != [True, True, False]
        print("ok  " if got == [True, True, False] else "FAIL", name, got)
    for first, second, right in SLEPT:
        got = int(outcome(Program([X("x", first), X("y", second)], [R("y", "acq"), K("x")]), "arm", {2: 1, 4: START}))
        failed += got != right
        print("ok  " if got == right else "FAIL", "asleep after x %s, y %s" % (first, second), got)

    with multiprocessing.Pool() as pool:
        for rule, model, awake, shapes, more, right in SEARCHES:
            for shape in shapes + (more if "--long" in sys.argv else []):
                count, example = search(pool, shape, rule, model, awake)
                failed += (example is not None) != right
                print("ok  " if (example is not None) == right else "FAIL", "%s%s on %s, %d threads, %d operations %s %s: %d programs, %s" % (
                    rule, "" if awake or rule != "the rule" else " without the 0", model, *shape, count, example or "one order in each"), flush=True)
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
