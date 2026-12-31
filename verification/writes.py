#!/usr/bin/env python3
"""Look for writes to words that a proof ties together which no contract sees.

usage: writes.py            compare the sources with the lists below
       writes.py --wrong    show that the check finds what it is for

M8 of docs/assumptions.md is about all writes to such a word. The contracts of
crates/velc-lock/src/seen.rs, `store_at` and `subtract_at` ask for the right orders, but
nothing stops other code of the unit, which Verus need not look at, from
`b.arrived.store(v, Relaxed)`. This reads the text of the crates that have such words. It
finds the usual ways to write to one, and is no proof that there is no other:

- Each atomic field of their types is in TYPES, as tied or as free.
- A write with a function of the atomic types, as a method or by its path, is on a free field, or it is
  in WRITES with its function and its orders: so is each one whose word has no field, such as a
  parameter. A pointer to the word counts as a write, unless only its address is taken.
- So is each write with the functions of word.rs, which promise nothing about other words.
- The address of a tied word, `&b.arrived`, goes to a function that Verus checks, or to one of READS, or its
  use is in WRITES: that is each call of a function that Verus does not check, each pointer and each name.
- The functions that have the contracts are called only in code that Verus checks, by their own names.
- The words that are a static of the library are named only where STATICS says.
- Assembly has no instruction for an atomic write in the whole library, and ASSEMBLY names each
  function of these crates that has any.

Not seen are:

- a write to the memory of the whole object, or through a pointer that is made from the address of the
  object, as another crate would have to do;
- a word that a pattern, a macro or a method of our own gives another name, and what a listed function that
  gets a word does with it but for the writes here;
- a wrong value: the lists have the places and the orders;
- what the kernel writes: the owner of a mutex with priority inheritance and the word of a robust one whose
  thread ended, which are no words of a proof.
"""
import collections
import functools
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1] / "crates"
HOMES = ("velc-lock", "velc-wait", "velc-thread_sync_extra", "velc-sem")
WAIT, EXTRA, SEM = "velc-wait/src/standalone.rs", "velc-thread_sync_extra/src/standalone.rs", "velc-sem/src/standalone.rs"
TIED = "tied"
OWNER, LIST, KIND = "only the owner of the mutex uses it", "the list of robust mutexes of one thread", "only a shared condition, which has no proof"
TYPES = {
    (WAIT, "Mutex"): {"held": TIED, "waiters": TIED, "recurse": OWNER, "prev": LIST, "next": LIST},
    (WAIT, "Cond"): {"gate": TIED, "waiters": TIED, "seq": KIND},
    (WAIT, "Waiter"): {"ready": TIED, "state": TIED},
    ("velc-wait/src/robust.rs", "Head"): {"next": LIST, "offset": LIST, "pending": LIST},
    ("velc-wait/src/queue.rs", "Links"): {"left": TIED},
    ("velc-wait/src/cond.rs", "Visitor"): {"word": TIED},
    ("velc-wait/src/gate.rs", "Entrance"): {"gate": TIED},
    # No proof has these, but each write to them stays in the list below.
    ("velc-lock/src/threads.rs", "List"): {"word": TIED, "first": TIED},
    (EXTRA, "Barrier"): dict.fromkeys(("gate", "phase", "arrived", "leaving", "entering"), TIED),
    # vstd makes each operation on these SeqCst, and a proof has to give it the right.
    (SEM, "Sem"): {"value": TIED, "waiters": TIED},
}
CONTRACTS = "the functions with the contracts"
WRITES = {
    CONTRACTS: {
        "velc-lock/src/seen.rs": {
            "exchange": ["a.compare_exchange order Relaxed"], "exchange_weak": ["a.compare_exchange_weak order Relaxed"], "swap": ["a.swap order"],
            "add_one": ["a.fetch_add SeqCst"], "subtract_one": ["a.fetch_sub order"], "latest": ["a.fetch_add SeqCst"], "write": ["a.store order"]},
        "velc-wait/src/normal.rs": {"swap_at": ["(*p).held.swap order"]},
        "velc-wait/src/cond.rs": {"store_at": ["(*p).store order"], "subtract_at": ["(*p).fetch_sub order"]},
        "velc-lock/src/word.rs": {"exchange": ["a.compare_exchange order Relaxed"], "exchange_weak": ["a.compare_exchange_weak order Relaxed"], "swap": ["a.swap order"]},
    },
    "the only word of its object: the lock, once, and the lock of the list of threads": {
        "velc-lock/src/sleeping.rs": {"attempt": ["signed::exchange(a) Acquire"], "queue": ["signed::swap(a) Acquire"], "give_back": ["signed::swap(a) Release"],
                                 "acquire": ["attempt(self.0)"], "try_acquire": ["attempt(self.0)"],
                                 "release": ["give_back(self.0)"]},
        "velc-lock/src/threads.rs": {"lock": ["self.word.compare_exchange Acquire Relaxed", "self.word.swap Acquire"], "drop": ["self.0.word.swap Release"],
                                     "insert": ["self.0.first.store Relaxed"], "remove": ["self.0.first.store Relaxed"]},
        EXTRA: {"begin_once": ["unsigned::exchange(a) Acquire", "unsigned::exchange(a) Relaxed"], "leave_once": ["unsigned::swap(a) Release"]},
    },
    "the child of a fork, which is alone": {"velc-lock/src/vm.rs": {"reset": ["word.store Relaxed"]}},
    "the number of the threads and the mode, which no proof has": {
        "velc-lock/src/threads.rs": {
            "join": ["self.0.try_update AcqRel Acquire"], "leave": ["self.0.try_update AcqRel Acquire"], "undo": ["self.0.fetch_sub AcqRel"],
            "begin_threads": ["self.0.compare_exchange AcqRel Acquire"], "begin_change": ["self.0.compare_exchange AcqRel Acquire"],
            "end_change": ["self.0.store Release"],
            "reset": ["LIST.first.store Relaxed", "LIST.word.store Relaxed", "LIVE.0.store SeqCst", "MODE.0.store Release"]},
    },
    "a mutex with priority inheritance or a robust one: no proof has its words": {
        "velc-wait/src/pi.rs": {"lock": ["m.held.compare_exchange Acquire Relaxed", "m.waiters.store Release"]},
        "velc-wait/src/owner.rs": {"give": ["m.held.swap SeqCst"], "leave_free": ["m.held.compare_exchange SeqCst SeqCst"],
                                   "leave_plain": ["m.held.compare_exchange Release Relaxed"], "spoil": ["m.waiters.store SeqCst"], "settle": ["pending.store SeqCst"]},
        "velc-wait/src/robust.rs": {
            "lock": ["m.held.compare_exchange SeqCst SeqCst", "m.waiters.fetch_add SeqCst", "m.waiters.fetch_sub SeqCst", "mark_and_wait(m.held)"],
            "give_up_all": ["m.held.swap SeqCst"],
            "pthread_mutex_consistent": ["m.held.compare_exchange_weak SeqCst SeqCst"]},
        WAIT: {"mark_and_wait": ["a.compare_exchange Release Relaxed"]},
    },
    "a shared condition, which has no proof": {
        WAIT: {"pthread_cond_destroy": ["c.waiters.fetch_or SeqCst"], "shared_cond_wait": ["c.waiters.fetch_sub SeqCst", "c.waiters.try_update SeqCst SeqCst"]},
    },
    "the proof gives the right, and vstd makes it SeqCst": {
        SEM: {"post": ["s.value.compare_exchange_weak"], "try_take": ["s.value.compare_exchange_weak"], "leave": ["s.waiters.fetch_sub_wrapping"],
              "wait_for_token": ["s.value.compare_exchange", "s.waiters.fetch_add_wrapping"]},
    },
    "a word that is no word of a proof: how often the owner has a mutex, and the list of robust mutexes": {
        "velc-wait/src/normal.rs": {"set_depth": ["depth.store Relaxed"]},
        "velc-wait/src/robust.rs": {"link": ["(*word(first).sub(1)).store Release"], "unlink": ["(*word(first).sub(1)).store Release", "(*word(prev)).store Release"]},
    },
    "only the name of the word, for the kernel": {
        EXTRA: {"futex": ["a.as_ptr"], "name_of": ["a.as_ptr"]},
        SEM: {"word": ["ptr::from_ref(s.value)"]},
    },
    "the memory of `sem_init`, which nobody uses yet": {
        SEM: {"place": ["a pointer(raw (*p).value)", "a pointer(raw (*p).waiters)"]},
    },
}
# It is private: the definition, the child of a fork, which is alone, and the proof.
STATICS = {"WORDS": {"velc-lock/src/vm.rs": ["", "reset", "words"]}}
CALL, POINTER = "a system call, which gets the address of a word", "reads the record of the thread"
ASSEMBLY = {
    "velc-lock/src/sleeping.rs": {"futex": CALL},
    "velc-lock/src/vm.rs": {"call": CALL},
    SEM: {"futex": CALL},
    EXTRA: {"futex_addr": CALL},
    "velc-wait/src/robust.rs": {"head": POINTER},
    WAIT: {"raw": CALL, "tid": POINTER},
}
# They get a word, have a contract that Verus believes or none, and do not write.
READS = {
    "id": "only a specification", "read": "a load", "live_signed": "ghost state", "address": "a name for the kernel", "name_of": "a name for the kernel",
    "doze": "FUTEX_WAIT", "futex": "FUTEX_WAIT", "wait_word": "FUTEX_WAIT",
}
NAMES = re.compile(r"\s*(?:\.(?:hidden|weak|set|globl) [\w, ]+\s*)*")
METHOD = re.compile(r"\.\s*(store|swap|compare_exchange(?:_weak)?|compare_and_swap|fetch_\w+|try_update|update(?=\s*\(\s*(?:Ordering::)?(?:Relaxed|Acquire|Release|AcqRel|SeqCst)\b)|as_ptr|get_mut)\s*\(")
PATH = re.compile(r"\bP?Atomic\w+(?:::<[^>]*>)?\s*::\s*(store|swap|compare_exchange(?:_weak)?|compare_and_swap|fetch_\w+|try_update|update|as_ptr|get_mut|from_ptr|from_mut)\b\s*(\(?)")
TYPE_ARGS = r"(?:\s*::\s*<(?:[^<>()]|\(\s*\))*>)?"
BY_WORD = re.compile(rf"\b(unsigned|signed)::(exchange|exchange_weak|swap){TYPE_ARGS}\s*\(\s*&?([\w.]+)")
ORDER = re.compile(r"\b(?:Relaxed|Acquire|Release|AcqRel|SeqCst|order)\b")
WITH_CONTRACT = "exchange|exchange_weak|swap|add_one|subtract_one|latest|write|store_at|subtract_at|swap_at"
CONTRACT = re.compile(rf"(?<![\w.])((?:\w+::)*)({WITH_CONTRACT})\b{TYPE_ARGS}(?!\s*:)")
ATOMIC = re.compile(r"\bP?Atomic(?:[UI](?:8|16|32|64|size)|Bool|Ptr)\b")
MACHINE = re.compile(r"\b(?:stl?x[rp][bh]?|stll?r[bh]?|stlur[bh]?|swpa?l?[bh]?|swpp\w*|casp?a?l?[bh]?|"
                     r"(?:ld|st)(?:add|clr|set|eor|smax|smin|umax|umin)a?l?[bh]?|lock|xchg[bwlq]?|cmpxchg\w*|xadd[bwlq]?)\b(?!\s*:)")


def plain(text):
    """Without comments. Strings stay, for the assembly."""
    return re.sub(r"//[^\n]*|/\*.*?\*/", lambda m: re.sub(r"[^\n]", " ", m[0]), text, flags=re.S)


def receiver(text, end):
    """The expression before the point at `end`."""
    at = end
    while at > 0:
        c = text[at - 1]
        if c in ")]":
            depth = 0
            while True:
                at -= 1
                depth += (text[at] in ")]") - (text[at] in "([")
                if not depth:
                    break
        elif c.isalnum() or c in "_.?:":
            at -= 1
        elif c.isspace() and re.match(r"\s*\.", text[at:]) and re.search(r"[\w)\]?]\s*$", text[:at]):
            at -= 1
        else:
            break
    return re.sub(r"\s", "", text[at:end])


def close(text, at):
    """The end of the pair of brackets that begins at `at`."""
    depth = 0
    for m in re.compile(r'"(?:[^"\\]|\\.)*"|[()\[\]{}]', re.S).finditer(text, at):
        depth += (m[0] in "([{") - (m[0] in ")]}")
        if not depth:
            return m.end()
    return len(text)


def orders(text, at):
    """The orders of the call whose arguments begin at `at`."""
    return "".join(f" {o}" for o in ORDER.findall(text[at:close(text, at)]))


def around(text, at):
    """The first line of the function around this place, or nothing. It ends with a brace below that line."""
    for m in reversed(list(re.finditer(r"^( *)[^\n]*?\bfn (\w+)[^\n]*", text[:text.find("\n", at)], re.M))):
        if re.match(r"[^{;]*;", re.sub(r"\[[^\]]*\]", "", text[m.end(2):at])):
            continue
        if m.end() >= at or m[0].rstrip().endswith("}") and m[0].count("{") == m[0].count("}"):
            if m.start() <= at <= m.end():
                return m
            continue
        end = re.compile(rf"^{m[1]}\}}", re.M).search(text, m.end())
        if end and at < end.start():
            return m
    return None


def function(text, at):
    m = around(text, at)
    return m[2] if m else ""


def checked(text, head):
    """Verus looks into the function with this first line."""
    marks = re.search(r"((?:^[ \t]*(?:#\[[^\n]*)?\n)*)\Z", text[:head.start()], re.M)[1]
    return "verifier::external" not in marks and any(
        m.end() <= head.start() < close(text, m.end() - 1) for m in re.finditer(r"\bverus!\s*\{", text))


def call_around(text, at):
    """The function in whose arguments this place is, or nothing."""
    depth = 0
    while at := at - 1:
        depth += (text[at] in ")]}") - (text[at] in "([{")
        if depth < 0 or not depth and text[at] in ";=":
            break
    name = re.search(r"([\w:.]+)(?:::<[^()]*>)?\s*\Z", text[:at])
    return name[1] if text[at] == "(" and name else ""


def fields(text, name):
    body = re.search(rf"\bstruct {name}\b[^{{;]*\{{(.*?)\n\}}", text, re.S)
    return {m[1]: m[2] for m in re.finditer(r"(\w+):\s*([^\n]*?),?\n", body[1] + "\n")} if body else None


def types_of(text):
    """The types with an atomic field that are no ghost state."""
    for m in re.finditer(r"(?<!ghost )(?<!tracked )\bstruct (\w+)\b[^;{(]*\{", text):
        if any(ATOMIC.search(kind) and "PointsTo" not in kind for kind in (fields(text, m[1]) or {}).values()):
            yield m[1]


@functools.cache
def writes_of(text, free, tied, takers):
    found = collections.defaultdict(list)
    for m in METHOD.finditer(text):
        who = receiver(text, m.start())
        last = re.search(r"\.(\w+)$", who)
        if last and last[1] in free:
            continue
        if m[1] == "as_ptr" and re.match(r"\s*\)\s*(?:\.expose_provenance\(\)|as usize)", text[m.end():]):
            continue
        found[function(text, m.start())].append(f"{who}.{m[1]}{orders(text, m.end() - 1)}")
    for m in PATH.finditer(text):
        # Also the bare name, which can be called later.
        found[function(text, m.start())].append(f"Atomic::{m[1]}{orders(text, m.start(2)) if m[2] else ' as a value'}")
    for m in BY_WORD.finditer(text):
        call = text.rindex("(", m.start(), m.start(3))
        found[function(text, m.start())].append(f"{m[1]}::{m[2]}({m[3]}){orders(text, call)}")
    for m in CONTRACT.finditer(text):
        path, head = m[1].split("::")[:-1], around(text, m.start())
        line = text[text.rfind(";", 0, m.start()) + 1:m.start()]
        if path and path[-1] not in ("seen", "unsigned", "signed", "word", "super", "self", "cond"):
            continue
        if re.search(r"\buse\b[^;]*\Z", line):
            other = re.match(r"\s+as\b", text[m.end():])
            if other or re.search(r"\b(?:unsigned|signed)::(?:\{[^}]*)?\Z", text[:m.start(2)]):
                found[function(text, m.start())].append(f"a name for {m[2]}")
        elif re.match(r"\s*\(", text[m.end():]):
            if not re.search(r"\bfn\s+\Z", text[:m.start()]) and not (head and checked(text, head)):
                found[function(text, m.start())].append(f"{m[2]} without a proof")
        elif path:
            found[function(text, m.start())].append(f"{m[0]} as a value")
    for m in re.finditer(rf"(?<!&)&\s*(raw\s+(?:const|mut)\s+|mut\s+)?((?:\(\*?&?[\w.]+\)|\w+)(?:\.\w+(?:\(\))?|\[[^\]]*\])*?)\s*\.\s*({'|'.join(sorted(tied))})\b(?!\s*[\w(.\[])", text):
        by = call_around(text, m.start())
        head = around(text, m.start())
        if by in ("Tracked", "Ghost") or head and re.search(r"\b(?:spec|proof) fn ", head[0]):
            continue
        if m[1] or by.split("::")[-1] not in takers:
            found[function(text, m.start())].append(f"{by or 'a pointer'}({m[1] and 'raw ' or ''}{m[2]}.{m[3]})")
    return {name: sorted(all_) for name, all_ in found.items()}


@functools.cache
def functions(text):
    """The functions that Verus checks, and the others."""
    both = set(), set()
    for m in re.finditer(r"^( *)[^\n]*?\bfn (\w+)[^\n]*", text, re.M):
        both[checked(text, m)].add(m[2])
    return both


def takers_of(home, crate):
    """Who may get a tied word: the functions that Verus checks, and all with the same name, but not one that
    writes to a word it gets without a contract; those with a contract, whose calls it checks; and READS."""
    bad, good = (set().union(*sets) for sets in zip(*(functions(text) for text in home.values())))
    for reason, group in WRITES.items():
        for name, all_ in group.items():
            if reason != CONTRACTS and name.startswith(crate + "/"):
                bad |= {who for who, writes in all_.items() if any(re.match(r"\w+\.\w+(?: |$)|\w+::\w+\(\w+\)", w) for w in writes) and who not in READS}
    return frozenset((good - bad) | set(READS) | set(WITH_CONTRACT.split("|")))


@functools.cache
def assembly_of(name, text):
    if name.endswith((".S", ".s")):
        return [("", text)]
    found = []
    for m in re.finditer(r"\b(?:global_)?asm!\s*\(", text):
        depth, at = 1, m.end()
        while depth:
            if text[at] == '"':
                at = re.compile(r'(?:[^"\\]|\\.)*"', re.S).match(text, at + 1).end()
                continue
            depth += {"(": 1, ")": -1}.get(text[at], 0)
            at += 1
        found.append((function(text, m.start()), " ".join(re.findall(r'"((?:[^"\\]|\\.)*)"', text[m.end():at], re.S))))
    return found


def look(sources):
    wrong = []
    home = {name: text for name, text in sources.items() if name.startswith(tuple(h + "/" for h in HOMES)) and name.endswith(".rs")}
    for (name, kind), known in TYPES.items():
        have = {f for f, t in (fields(home.get(name, ""), kind) or {}).items() if ATOMIC.search(t)}
        if have != set(known):
            wrong.append(f"{name}: the atomic fields of {kind} are {sorted(have)}, the list has {sorted(known)}")
    for name, text in home.items():
        wrong += [f"{name}: {kind} has an atomic field and is in no list" for kind in types_of(text) if (name, kind) not in TYPES]
        free = {f for (where, _), known in TYPES.items() if where.split("/")[0] == name.split("/")[0] for f, why in known.items() if why != TIED}
        tied = {f for (where, _), known in TYPES.items() if where.split("/")[0] == name.split("/")[0] for f, why in known.items() if why == TIED}
        free -= tied
        listed = collections.defaultdict(list)
        for group in WRITES.values():
            for who, all_ in group.get(name, {}).items():
                listed[who] += all_
        have = writes_of(text, frozenset(free), frozenset(tied | {"0"}), takers_of(home, name.split("/")[0]))
        for who in sorted(set(listed) | set(have)):
            if sorted(listed[who]) != have.get(who, []):
                wrong.append(f"{name}: {who or 'no function'} writes by {have.get(who, [])}, the list has {sorted(listed[who])}")
        have = sorted({who for who, code in assembly_of(name, text) if who or not NAMES.fullmatch(code)})
        if have != sorted(ASSEMBLY.get(name, {})):
            wrong.append(f"{name}: assembly in {have}, the list has {sorted(ASSEMBLY.get(name, {}))}")
    for word, places in STATICS.items():
        for name, text in sources.items():
            have = sorted(function(text, m.start()) for m in re.finditer(rf"\b{word}\b", text))
            if have != sorted(places.get(name, [])):
                wrong.append(f"{name}: {word} is named in {have}, the list has {sorted(places.get(name, []))}")
    for name, text in sources.items():
        for who, code in assembly_of(name, text):
            if m := MACHINE.search(code):
                wrong.append(f"{name}: assembly in {who or 'no function'} writes by {m[0]}")
    return wrong


def read():
    paths = [p for p in sorted(ROOT.rglob("*")) if p.suffix in (".rs", ".S", ".s") and p.is_file() and "target" not in p.parts]
    return {str(p.relative_to(ROOT)): plain(p.read_text()) for p in paths}


# File, what is there once, and what a wrong version has in its place.
DESTROY = "        let left = b.leaving.load(Acquire);"
WRONG = [
    (EXTRA, DESTROY, "        b.arrived.store(0, Relaxed);\n" + DESTROY),
    (EXTRA, DESTROY, "        b\n            .arrived\n            .fetch_and(0, Relaxed);\n" + DESTROY),
    (EXTRA, DESTROY, "        let _ = b.arrived.try_update(Relaxed, Relaxed, |n| Some(n + 1));\n" + DESTROY),
    (EXTRA, DESTROY, "        let a = &b.arrived;\n        a.store(0, Relaxed);\n" + DESTROY),
    (EXTRA, DESTROY, "        unsafe { b.arrived.as_ptr().write(0) };\n" + DESTROY),
    (EXTRA, DESTROY, "        let _ = unsigned::swap(&b.arrived, 0, Relaxed, Tracked::assume_new(), Tracked::assume_new());\n" + DESTROY),
    (EXTRA, DESTROY, "        let _ = unsigned::swap::<()>(&b.arrived, 0, Relaxed, Tracked::assume_new(), Tracked::assume_new());\n" + DESTROY),
    (EXTRA, "unsigned::exchange::<()>(a, 1, 3, Relaxed,", "unsigned::exchange::<()>(a, 1, 3, Acquire,"),
    (EXTRA, DESTROY, "        AtomicU32::store(&b.arrived, 0, Relaxed);\n" + DESTROY),
    (EXTRA, DESTROY, "        let put = AtomicU32::store;\n        put(&b.arrived, 0, Relaxed);\n" + DESTROY),
    (EXTRA, DESTROY, "        unsafe { core::ptr::from_ref(&b.arrived).cast::<u32>().cast_mut().write(0) };\n" + DESTROY),
    (EXTRA, DESTROY, "        unsafe { (&raw const b.arrived).cast_mut().cast::<u32>().write_volatile(0) };\n" + DESTROY),
    (EXTRA, DESTROY, "        let _ = seen::swap(&b.arrived, 0, Relaxed, Tracked::assume_new(), Tracked::assume_new());\n" + DESTROY),
    (EXTRA, DESTROY, "        write(&b.arrived, 0, Relaxed, Tracked::assume_new(), Tracked::assume_new());\n" + DESTROY),
    (EXTRA, DESTROY, "        use unsigned::swap as other;\n        let _ = other(a, 0, Relaxed, Tracked::assume_new());\n" + DESTROY),
    (EXTRA, DESTROY, "        let other = unsigned::swap;\n        let _ = other(a, 0, Relaxed, Tracked::assume_new());\n" + DESTROY),
    (EXTRA, "use seen::{Comer, Eyes, Present, read, subtract_one, write};", "use seen::{Comer, Eyes, Present, read, subtract_one, write, write as put};"),
    (EXTRA, "use proof::{word::unsigned, *};", "use proof::{word::unsigned::{self, swap}, *};"),
    ("velc-wait/src/normal.rs", "set_depth(&m.recurse, n);\n            return (0, Tracked(share), Tracked(None), Ghost(true));", "set_depth(&m.held, n);\n            return (0, Tracked(share), Tracked(None), Ghost(true));"),
    (WAIT, "a.compare_exchange(v, expected, Release, Relaxed)", "a.compare_exchange(v, expected, Relaxed, Relaxed)"),
    (WAIT, "fn pause() {", "fn pause() {\n    mark_and_wait(&m.held, 0, core::ptr::null(), 0, false);"),
    (EXTRA, DESTROY, '        unsafe { asm!("stlr wzr, [{}]", in(reg) &b.arrived) };\n' + DESTROY),
    (EXTRA, "    entering: AtomicU32,", "    entering: AtomicU32,\n    more: AtomicU32,"),
    ("velc-wait/src/normal.rs", "(*p).held.swap(0, order)", "(*p).waiters.swap(0, order)"),
    ("velc-wait/src/normal.rs", "    depth.store(n, Relaxed);", "    depth.store(n, Relaxed);\n    depth.store(n, Relaxed);"),
    ("velc-wait/src/owner.rs", "    m.waiters.store(u32::MAX, SeqCst);", "    m.waiters.store(u32::MAX, SeqCst);\n    m.held.store(0, Relaxed);"),
    (WAIT, "struct Waiter {", "struct Other {\n    word: AtomicU32,\n}\nstruct Waiter {"),
    (SEM, "    waiters: PAtomicU32,", "    waiters: PAtomicU32,\n    other: AtomicU32,"),
    ("velc-lock/src/vm.rs", "static WORDS: ", "fn other() {\n    let _ = &WORDS;\n}\nstatic WORDS: "),
    ("velc-lock/src/sleeping.rs", "signed::swap::<Storage>(a, FREE, Ordering::Release,",
     "signed::swap::<Storage>(a, FREE, Ordering::Relaxed,"),
    ("velc-lock/src/sleeping.rs", "fn wake(word: *const AtomicI32) {",
     "fn wake(word: *const AtomicI32) {\n    let _ = unsafe { signed::swap::<Storage>((&*word), FREE, Ordering::Release, Tracked::assume_new(), Tracked::assume_new()) };"),
    ("velc-thread/src/gate_x86_64.S", ".text", ".text\n    lock incl (%rdi)"),
]


def main():
    sources = read()
    wrong = look(sources)
    print(*wrong, sep="\n")
    failed = bool(wrong)
    if "--wrong" in sys.argv:
        for name, right, other in WRONG:
            if sources[name].count(right) != 1:
                print(f"FAIL {name}: {sources[name].count(right)} times {right!r}")
                failed = True
                continue
            found = [w for w in look({**sources, name: sources[name].replace(right, other)}) if w not in wrong]
            failed |= not found
            print("ok  " if found else "FAIL", name, repr(other)[:90], "->", (found or ["not found"])[0])
    if not failed:
        print(f"{sum(t == TIED for known in TYPES.values() for t in known.values())} tied words, "
              f"{sum(len(w) for group in WRITES.values() for file in group.values() for w in file.values())} writes to words, each in the list")
    return failed


if __name__ == "__main__":
    sys.exit(main())
