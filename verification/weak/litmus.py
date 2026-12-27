#!/usr/bin/env python3
"""Small programs under the C11, RC11 and AArch64 memory models, all executions.

usage: litmus.py [--long]

What the proofs with several atomic words take for granted (M8 of
docs/assumptions.md) is that there is one order of all operations that agrees with
the order in each thread, with the order of the writes to each word, and has each
read after the write that it reads: `one_order` below. Loom cannot look for its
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

An operation is (kind, word, order): R loads, W stores, X exchanges. The value of a
write is its own name, so no two writes are taken for each other.

No execution is left out because a contract of seen.rs would not hold in it. What
these require is proved for steps that are in one order, so it is no reason for one. Until
a review `broken` left out the executions in which a plain store follows a write that its
thread had not seen, and those in which a load that leaves its word loose was no news.
"""
import itertools
import sys

GETS, GIVES = ("acq", "sc"), ("rel", "sc")
START = -1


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
        self.ops, self.thread, self.po = [], [], []
        for t, ops in enumerate(threads):
            first = len(self.ops)
            self.ops += ops
            self.thread += [t] * len(ops)
            self.po += itertools.combinations(range(first, len(self.ops)), 2)
        self.n = len(self.ops)
        self.words = sorted({w for _, w, _ in self.ops})
        self.writes = {w: [i for i, o in enumerate(self.ops) if o[1] == w and o[0] in "WX"] for w in self.words}
        self.reads = [i for i, o in enumerate(self.ops) if o[0] in "RX"]

    def executions(self):
        """Every (rf, mo) in which an exchange reads the write just before its own."""
        for orders in itertools.product(*(itertools.permutations(self.writes[w]) for w in self.words)):
            place = {w: list(o) for w, o in zip(self.words, orders)}
            fixed, free = {}, []
            for r in self.reads:
                kind, word, _ = self.ops[r]
                if kind == "X":
                    at = place[word].index(r)
                    fixed[r] = place[word][at - 1] if at else START
                else:
                    free.append(r)
            for choice in itertools.product(*([START] + self.writes[self.ops[r][1]] for r in free)):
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
        if model in ("arm", "ldapr", "early"):
            return self.arm(reads, mo, fr, model)
        hb = self.hb(rf)
        if any(row >> i & 1 for i, row in enumerate(hb)):
            return False
        eco = closure(reads + mo + fr, self.n)
        if any(hb[a] >> b & 1 and eco[b] >> a & 1 for a in range(self.n) for b in range(self.n)):
            return False
        return model == "c11" or not cyclic(self.po + reads, self.n)

    def arm(self, reads, mo, fr, model="arm"):
        ops, thread = self.ops, self.thread
        inner = [(a, b) for a, b in self.po if ops[a][1] == ops[b][1]]
        if cyclic(inner + reads + mo + fr, self.n):
            return False
        # An exchange is a load (2i) and a store (2i+1).
        load, store = (lambda i: 2 * i), (lambda i: 2 * i + 1)
        ob = [(load(i), store(i)) for i, o in enumerate(ops) if o[0] == "X"]
        for a, b in self.po:
            (ka, _, oa), (kb, _, ob_) = ops[a], ops[b]
            after = [f(b) for f, k in ((load, "RX"), (store, "WX")) if kb in k]
            if ka in "RX" and oa in GETS:
                ob += [(load(a), e) for e in after]
            if kb in "WX" and ob_ in GIVES:
                ob += [(f(a), store(b)) for f, k in ((load, "RX"), (store, "WX")) if ka in k]
            waits = model == "arm" or model == "ldapr" and kb == "X"
            if waits and ka in "WX" and oa in GIVES and kb in "RX" and ob_ in GETS:
                ob.append((store(a), load(b)))
        outer = [(store(a), load(b)) for a, b in reads if thread[a] != thread[b]]
        outer += [(store(a), load(b)) for a, b in reads
                  if thread[a] == thread[b] and ops[a][0] == "X" and ops[b][2] in GETS]
        outer += [(store(a), store(b)) for a, b in mo if thread[a] != thread[b]]
        outer += [(load(a), store(b)) for a, b in fr if thread[a] != thread[b]]
        return not cyclic(ob + outer, 2 * self.n)

    def one_order(self, rf, place):
        reads, mo, _ = self.relations(rf, place)
        return not cyclic(self.po + reads + mo, self.n)

    def pairs(self):
        """The old wording of M8: after an exchange that does not acquire no write to
        another word without a release."""
        return all(ops_b[0] == "R" or ops_a[1] == ops_b[1] or ops_a[0] != "X" or ops_a[2] in GETS or ops_b[2] in GIVES
                   for ops_a, ops_b in ((self.ops[a], self.ops[b]) for a, b in self.po))

    def calm(self, loads=True, stores=True, plain=("rel",), excused=lambda order: order in GETS):
        """What the contracts of seen.rs ask for. A store has a release. It and each load
        without an acquire leave the word loose. An exchange that acquires makes up for
        the earlier steps on its word, and after a release it may come although another
        word is still loose."""
        for t in set(self.thread):
            loose, adrift = set(), set()
            for i in (i for i in range(self.n) if self.thread[i] == t):
                kind, word, order = self.ops[i]
                if kind == "W" and order not in plain:
                    return False
                before = adrift if kind == "X" and excused(order) else loose
                if kind in "WX" and order not in GIVES and before - {word}:
                    return False
                if kind == "X" and order in GETS:
                    loose = adrift - {word}
                elif kind == "X" or kind == "W" and stores or kind == "R" and loads and order not in GETS:
                    loose.add(word)
                    adrift.add(word)
                if kind in "WX" and order in GIVES:
                    adrift = set()
                adrift &= loose
        return True

    def no_loads(self):
        """As if a load of something that the thread knew left nothing loose."""
        return self.calm(loads=False)

    def no_stores(self):
        """As if a store left nothing loose, whatever its order."""
        return self.calm(stores=False, plain=("rlx", "rel"))

    def plain_stores(self):
        """As if a relaxed store were like a relaxed exchange. A later exchange of the word
        with an acquire may take the value from the store while no other thread has it."""
        return self.calm(plain=("rlx", "rel"))

    def too_lax(self):
        """As if a release made up for a later exchange that does not acquire."""
        return self.calm(excused=lambda order: True)


def broken(program, model):
    """An execution that the model allows and that no single order explains."""
    for rf, place in program.executions():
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
# on AArch64. `calm` lets the first thread do none of those that may.
HANDED = [("x %s, y %s %s" % (first, {"X": "exchange", "W": "store"}[kind], second), [W("x", first), (kind, "y", second)], old)
          for first, kind, second, old in (
              ("rlx", "X", "rlx", 1), ("rlx", "X", "acq", 1), ("rlx", "W", "rlx", 1), ("rlx", "X", "rel", 0), ("rlx", "W", "rel", 0),
              ("rel", "X", "rlx", 1), ("rel", "X", "acq", 0), ("rel", "W", "rlx", 1), ("rel", "X", "rel", 0), ("rel", "W", "rel", 0))]
# The first load finds the old value, so the thread knows it. The second one finds a store
# that comes after the exchange of this thread.
KNOWN = ([R("x", "acq"), R("x"), X("y")], [R("y", "acq"), W("x", "rel")])
# The exchange of y with an acquire takes the store before it, which the others see late.
BUFFERED = ([W("y"), X("y", "acq"), X("x")], [R("x", "acq"), W("y", "rel")])


WEAKER = {"rlx": (), "acq": ("rlx",), "rel": ("rlx",), "sc": ("acq", "rel")}


def bodies(length, words, kinds, rule):
    """What one thread may do by this rule. Only the weakest: a stronger order never
    allows an execution that a weaker one forbids."""
    ops = [(k, w, o) for k in kinds for w in words for o in WEAKER
           if not (k == "R" and o in ("rel", "sc")) and not (k == "W" and o in ("acq", "sc"))]
    good = {b: None for b in itertools.product(ops, repeat=length) if rule(Program(b))}
    return [b for b in good if not any(
        b[:i] + ((k, w, o),) + b[i + 1:] in good for i, (k, w, was) in enumerate(b) for o in WEAKER[was])]


def search(threads, length, words, kinds, rule, model):
    """Programs that keep the rule, and the first with an execution that no single
    order explains."""
    count = 0
    for program in itertools.combinations_with_replacement(bodies(length, words, kinds, rule), threads):
        count += 1
        if broken(Program(*program), model):
            return count, program
    return count, None


def main():
    failed = 0
    models = ("c11", "rc11", "arm")
    for name, threads, wanted, right in LITMUS:
        got = tuple(int(outcome(Program(*threads), m, wanted)) for m in models)
        failed += got != right
        print("ok  " if got == right else "FAIL", name, dict(zip(models, got)))
    for name, threads, right in ORDER:
        got = tuple(int(broken(Program(*threads), m) is not None) for m in models)
        failed += got != right
        print("ok  " if got == right else "FAIL", "no single order:", name, dict(zip(models, got)))
    taker = [X("y", "acq"), X("x", "sc")]
    for name, giver, old in HANDED:
        program = Program(giver, taker)
        got, calm = int(outcome(program, "arm", {2: 1, 3: START})), int(Program(giver).calm())
        good = got == old and not (old and calm) and (calm or old or giver[0][2] == "rlx")
        failed += not good
        print("ok  " if good else "FAIL", "handed over by", name, {"old value": got, "calm": calm})
    got = [broken(Program(*KNOWN), "arm") is not None, Program(*KNOWN).no_loads(), Program(*KNOWN).calm()]
    failed += got != [True, True, False]
    print("ok  " if got == [True, True, False] else "FAIL", "a load of a known value is late", got)
    got = [broken(Program(*BUFFERED), "arm") is not None, Program(*BUFFERED).plain_stores(), Program(*BUFFERED).calm()]
    failed += got != [True, True, False]
    print("ok  " if got == [True, True, False] else "FAIL", "an acquire of an own store", got)

    shapes = [(2, 2, "xy", "RWX"), (2, 3, "xyz", "X"), (3, 2, "xyz", "RX")]
    shapes += [(2, 3, "xy", "RWX"), (3, 2, "xyz", "RWX"), (4, 2, "xyz", "RX"), (2, 4, "xy", "X")] if "--long" in sys.argv else []
    rules = [("calm", Program.calm, "arm", False), ("calm", Program.calm, "ldapr", False), ("calm", Program.calm, "early", True),
             ("the old wording", Program.pairs, "arm", True), ("loads of known values left out", Program.no_loads, "arm", True),
             ("stores left out", Program.no_stores, "arm", True), ("a release before any exchange", Program.too_lax, "arm", True)]
    found = {(name, model): False for name, _, model, _ in rules}
    for shape in shapes:
        for name, rule, model, bad in rules:
            if found[name, model] and bad:
                continue
            count, example = search(*shape, rule, model)
            found[name, model] |= example is not None
            print("%d threads, %d operations %s on %s, %s, %s: %d programs, %s" % (
                *shape, name, model, count, example or "one order in each"), flush=True)
    for name, _, model, right in rules:
        failed += found[name, model] != right
        print("ok  " if found[name, model] == right else "FAIL", name, "on", model,
              "is not enough" if found[name, model] else "is enough for these")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
