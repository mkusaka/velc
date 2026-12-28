#!/usr/bin/env python3
"""Look for writes to words that a proof ties together which no contract sees.

usage: writes.py            compare the sources with the lists below
       writes.py --wrong    show that the check finds what it is for

M8 of docs/assumptions.md is about all writes to such a word. The contracts of
crates/velc-lock/src/seen.rs, `store_at` and `subtract_at` ask for the right orders, but
nothing stops other code of the unit, which Verus need not look at, from
`b.arrived.store(v, Relaxed)`. This reads the text of the crates that have such words:

- Each atomic field of their types is in TYPES, as tied or as free.
- A write by a method of the atomic types is on a free field, or it is in WRITES with its
  function: so is each one whose receiver has no field, such as a parameter. A pointer to
  the word counts as a write, unless only its address is taken.
- So is each write with the functions of word.rs, which promise nothing about other words.
- The words that are a static of the library are named only where STATICS says.
- Assembly has no instruction for an atomic write in the whole library, and ASSEMBLY names each
  function of these crates that has any.

It does not see a pointer that is made from the address of an object, as another crate would
have to do, nor what the kernel writes: that is the owner of a mutex with priority
inheritance and the word of a robust one whose thread ended, which are no words of a proof.
"""
import collections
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
    (EXTRA, "Barrier"): dict.fromkeys(("gate", "phase", "arrived", "leaving", "entering"), TIED),
    # vstd makes each operation on these SeqCst, and a proof has to give it the right.
    (SEM, "Sem"): {"value": TIED, "waiters": TIED},
}
WRITES = {
    "the functions with the contracts": {
        "velc-lock/src/seen.rs": {
            "exchange": ["a.compare_exchange"], "exchange_weak": ["a.compare_exchange_weak"], "swap": ["a.swap"], "add_one": ["a.fetch_add"],
            "subtract_one": ["a.fetch_sub"], "latest": ["a.fetch_add"], "write": ["a.store"]},
        "velc-wait/src/cond.rs": {"store_at": ["(*p).store"], "subtract_at": ["(*p).fetch_sub"]},
        "velc-lock/src/word.rs": {"exchange": ["a.compare_exchange"], "exchange_weak": ["a.compare_exchange_weak"], "swap": ["a.swap"]},
    },
    "the only word of its object: the lock, once, and the lock of the list of threads": {
        "velc-lock/src/lib.rs": {"attempt": ["signed::exchange(a)"], "queue": ["signed::swap(a)"], "give_back": ["signed::swap(a)"],
                                 "reset": ["self.0.store"]},
        "velc-lock/src/threads.rs": {"lock": ["word().compare_exchange", "word().swap"], "unlock": ["word().swap"],
                                     "insert": ["first().store"], "remove": ["first().store"]},
        EXTRA: {"begin_once": ["unsigned::exchange(a)", "unsigned::exchange(a)"], "leave_once": ["unsigned::swap(a)"]},
    },
    "a mutex with priority inheritance or a robust one: no proof has its words": {
        "velc-wait/src/pi.rs": {"lock": ["m.held.compare_exchange", "m.waiters.store"], "unlock": ["m.held.compare_exchange"]},
        "velc-wait/src/robust.rs": {
            "lock": ["m.held.compare_exchange", "m.waiters.fetch_add", "m.waiters.fetch_sub"], "lock_inheriting": ["m.held.compare_exchange"],
            "leave_free": ["m.held.compare_exchange"], "give": ["m.held.swap"], "give_up_all": ["m.held.swap"], "spoil": ["m.waiters.store"],
            "pthread_mutex_consistent": ["m.held.compare_exchange_weak"]},
        WAIT: {"mark_and_wait": ["a.compare_exchange"]},
    },
    "a shared condition, which has no proof": {
        WAIT: {"pthread_cond_destroy": ["c.waiters.fetch_or"], "shared_cond_wait": ["c.waiters.fetch_sub", "c.waiters.try_update"]},
    },
    "the proof gives the right, and vstd makes it SeqCst": {
        SEM: {"post": ["s.value.compare_exchange_weak"], "try_take": ["s.value.compare_exchange_weak"], "leave": ["s.waiters.fetch_sub_wrapping"],
              "wait_for_token": ["s.value.compare_exchange", "s.waiters.fetch_add_wrapping"]},
    },
    "a word that is no word of a proof: how often the owner has a mutex, and the list of robust mutexes": {
        "velc-wait/src/normal.rs": {"set_depth": ["depth.store"]},
        "velc-wait/src/robust.rs": {"link": ["(*word(first).sub(1)).store"], "unlink": ["(*word(first).sub(1)).store", "(*word(prev)).store"]},
    },
    "only the name of the word, for the kernel": {
        EXTRA: {"futex": ["a.as_ptr"], "name_of": ["a.as_ptr"]},
    },
}
STATICS = {"__velc_vm_lock": {
    "velc-lock/src/vm.rs": ["", "", "words"],
    # The definition, and the child of a fork, which is alone.
    "velc-rt/src/lib.rs": ["", "", "reset_thread_after_fork_or_start"],
}}
# Outside of a function there are only names of symbols.
CALL, POINTER = "a system call, which gets the address of a word", "reads the record of the thread"
ASSEMBLY = {
    "velc-lock/src/lib.rs": {"futex": CALL},
    "velc-lock/src/vm.rs": {"call": CALL},
    SEM: {"futex": CALL},
    EXTRA: {"futex_addr": CALL},
    "velc-wait/src/robust.rs": {"head": POINTER},
    WAIT: {"raw": CALL, "tid": POINTER},
}
NAMES = re.compile(r"\s*(?:\.(?:hidden|weak|set|globl) [\w, ]+\s*)*")
METHOD = re.compile(r"\.\s*(store|swap|compare_exchange(?:_weak)?|compare_and_swap|fetch_\w+|try_update|update(?=\s*\(\s*(?:Ordering::)?(?:Relaxed|Acquire|Release|AcqRel|SeqCst)\b)|as_ptr|get_mut)\s*\(")
BY_WORD = re.compile(r"\b(unsigned|signed)::(exchange|exchange_weak|swap)\s*\(\s*&?([\w.]+)")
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


def function(text, at):
    """The function around this place, or nothing. It ends with a brace below its first line."""
    for m in reversed(list(re.finditer(r"^( *)[^\n]*?\bfn (\w+)[^\n]*", text[:text.find("\n", at)], re.M))):
        if re.match(r"[^{;]*;", re.sub(r"\[[^\]]*\]", "", text[m.end(2):at])):
            continue
        if m.end() >= at or m[0].rstrip().endswith("}") and m[0].count("{") == m[0].count("}"):
            if m.start() <= at <= m.end():
                return m[2]
            continue
        end = re.compile(rf"^{m[1]}\}}", re.M).search(text, m.end())
        if end and at < end.start():
            return m[2]
    return ""


def fields(text, name):
    body = re.search(rf"\bstruct {name}\b[^{{;]*\{{(.*?)\n\}}", text, re.S)
    return {m[1]: m[2] for m in re.finditer(r"(\w+):\s*([^\n]*?),?\n", body[1] + "\n")} if body else None


def types_of(text):
    """The types with an atomic field that are no ghost state."""
    for m in re.finditer(r"(?<!ghost )(?<!tracked )\bstruct (\w+)\b[^;{(]*\{", text):
        if any(ATOMIC.search(kind) and "PointsTo" not in kind for kind in (fields(text, m[1]) or {}).values()):
            yield m[1]


def writes_of(text, free):
    found = collections.defaultdict(list)
    for m in METHOD.finditer(text):
        who = receiver(text, m.start())
        last = re.search(r"\.(\w+)$", who)
        if last and last[1] in free:
            continue
        if m[1] == "as_ptr" and re.match(r"\s*\)\s*(?:\.expose_provenance\(\)|as usize)", text[m.end():]):
            continue
        found[function(text, m.start())].append(f"{who}.{m[1]}")
    for m in BY_WORD.finditer(text):
        found[function(text, m.start())].append(f"{m[1]}::{m[2]}({m[3]})")
    return {name: sorted(all_) for name, all_ in found.items()}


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
        free -= {f for (where, _), known in TYPES.items() if where.split("/")[0] == name.split("/")[0] for f, why in known.items() if why == TIED}
        listed = collections.defaultdict(list)
        for group in WRITES.values():
            for who, all_ in group.get(name, {}).items():
                listed[who] += all_
        have = writes_of(text, free)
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
    (EXTRA, DESTROY, "        let _ = unsigned::swap(&b.arrived, 0, Relaxed, Tracked::assume_new());\n" + DESTROY),
    (EXTRA, DESTROY, '        unsafe { asm!("stlr wzr, [{}]", in(reg) &b.arrived) };\n' + DESTROY),
    (EXTRA, "    entering: AtomicU32,", "    entering: AtomicU32,\n    more: AtomicU32,"),
    ("velc-wait/src/normal.rs", "    depth.store(n, Relaxed);", "    depth.store(n, Relaxed);\n    depth.store(n, Relaxed);"),
    ("velc-wait/src/robust.rs", "    m.waiters.store(u32::MAX, SeqCst);", "    m.waiters.store(u32::MAX, SeqCst);\n    m.held.store(0, Relaxed);"),
    (WAIT, "struct Waiter {", "struct Other {\n    word: AtomicU32,\n}\nstruct Waiter {"),
    (SEM, "    waiters: PAtomicU32,", "    waiters: PAtomicU32,\n    other: AtomicU32,"),
    ("velc-rt/src/lib.rs", 'unsafe extern "C" fn __velc_tls_drop() {', 'unsafe extern "C" fn __velc_tls_drop() {\n    __velc_vm_lock[0].store(0, Relaxed);'),
    ("velc-cancel/src/gate_x86_64.S", ".text", ".text\n    lock incl (%rdi)"),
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
