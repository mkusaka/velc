# One order for several atomic words

M8 in [assumptions.md](assumptions.md) says when the steps on several words can be put
in one order. This page says what that covers, what a library of views can do about it,
and what was tried. `verification/weak/litmus.py` checks the statements about the memory
models; it needs only Python.

## What is assumed, and where

Verus lets a proof open an invariant around one atomic operation, as if all threads took
turns. For relaxed operations that is an assumption: there has to be one order of all
steps that keeps the order in each thread, the order of the writes to each word, and puts
each read after the write that it reads. One word always has such an order (coherence).
Several words need it if one proof ties them together. That is so if they are in one
invariant, and also if ghost state goes from one invariant to another.

| object | words | tied by | atomic steps in proofs | writes without a release |
|---|---|---|---:|---:|
| mutex | `held`, `waiters` | one invariant | 6 | 1 |
| barrier | `gate`, `arrived`, `phase`, `leaving`, `entering` | one invariant for three, the desk for the others | 13 | 2 |
| `vm.rs` | `inside`, `waiting` | one invariant | 6 | 0 |
| condition | `gate`, and the words of each waiter and signal | the content of the gate and the shares, which go between three kinds of invariants | 10 | 1 |

The first three were named by M8 before. The condition was not, since each of its invariants has
one word. The other objects (lock, stream lock, reader-writer lock, once, spin lock) have
one word each. The semaphore has two words and uses `SeqCst` only (M1).

## What the models say

| | C11 | RC11 | AArch64 |
|---|---|---|---|
| one order if every operation acquires and releases | yes | yes | yes |
| one order if each step only acquires, or only what follows releases | no | yes | yes |
| one order for relaxed operations | no | yes | no |

- RC11 has the order for free, because it forbids every cycle of `sb` and `rf`. The view
  logics for Rust (ORC11 and iRC11 in RustBelt Relaxed) are built on that rule. Neither
  rustc nor AArch64 keeps it: both may move a relaxed store in front of a relaxed load.
  A library with this rule as an axiom would prove M8 from something that is false here.
- C11 without that rule gives the order only if all operations acquire and release.
- AArch64 and x86-64 give it if each thread keeps a condition, `calm` below. So the
  condition comes from the machines and not from the language, and it also needs the
  compiler not to move operations over an acquire or a release. C11 forbids most of that,
  but not that an acquire comes before an earlier release of its thread to another word.
  AArch64 keeps these two in order for LDAR, LDAXR, CASA and SWPA, and not for LDAPR:
  `litmus.py` finds a program that breaks with it (`early`). rustc makes the exchanges from
  the first kind, and LLVM moves no atomic operation over another one that is ordered.
  `verification/acquires.py` looks for the other kind in the library that is built.

M8 stated the condition for exchanges only until now. That was too weak: a relaxed load before a
store to another word is enough to lose the order. `litmus.py` finds the example.

The condition `calm`: an operation that reads a word without an acquire leaves this word
*loose* for the thread, and so does each plain store, which has to release. While a word is
loose, the thread writes to other words only with a release. An exchange with an acquire on
the word ends this.

There is one more way: a word that is loose, but after which the thread made a write with a
release, no longer stops an exchange with an acquire on another word. The release comes after
the step on the loose word, and the acquire after the release. A word without such a release
is *adrift*. A thread needs this as soon as its calls and the parts of a call share
one pair of `Eyes`: it gives a mutex back with a release and takes the next one with an
acquire. For an exchange that does not acquire the release is not enough; `litmus.py` finds
the example.

### Why this is enough on AArch64

Take a cycle in the order of each thread, the order of the writes to each word, and from
each write to its reads. It goes from thread to thread by writes that another thread reads
or writes over. So it is made of pieces in one thread that begin with a step `a`, which
reads a write of another thread or comes after it, and end with a write `b`. If in each
piece the store of `b` is ordered after that write in "ordered-before" of the architecture,
the whole cycle is in there, which the architecture excludes.

- `b` releases: it is after all steps of its thread, `a` among them.
- `b` is on the word of `a`: it comes later in the order of the writes to that word.
- `b` is an exchange on another word, with an acquire. If `a` is an acquire, `b` is after
  it. If not, `a` left its word loose, and as that is not adrift, there is a write with a
  release at `a` or after it. `b` is after that one (this is where LDAPR would not do).
- `b` is an exchange on another word, without an acquire. Then nothing is loose but its own
  word, so there is an exchange `c` with an acquire in between that ended it, or `a` is an
  acquire. `b` is after `c`. If `c` was allowed by a release, `c` is after `a` as above.
  If `c` is on the word of `a`, it reads a write of another thread that is not older than
  the one of `a`, or one of its own thread, which is an exchange or a store with a release.
  An acquire is after both of these, and they are after the write of the other thread.
- `a` is an exchange that comes after a write of another thread and reads a later one of its
  own thread. Then the piece begins at that one.

The last two do not hold for a store without a release: an acquire of the same word may
take the value from it while no other thread has it. So `write` asks for a release.
This is an argument on paper about the model, and `litmus.py` is a test of it.

### How far the test goes

`litmus.py` makes the programs of a given size that keep `calm`, each with the weakest
orders that `calm` permits, since a stronger one allows no more executions. It lists all
executions that the model of AArch64 allows and looks for one without a single order. It finds none. So
the rule is supported by an exhaustive search within the bounds below. It is not proved:
nothing is shown for larger programs but by the argument above.

| threads | operations in each | words | kinds of operation | programs | run |
|---:|---:|---:|---|---:|---|
| 2 | 2 | 2 | load, store, exchange | 990 | always |
| 2 | 3 | 3 | exchange | 6216 | always |
| 3 | 2 | 3 | load, exchange | 27720 | always |
| 2 | 3 | 2 | load, store, exchange | 57970 | `--long` |
| 3 | 2 | 3 | load, store, exchange | 198485 | `--long` |
| 2 | 4 | 2 | exchange | 4656 | `--long` |
| 4 | 2 | 3 | load, exchange | 395010 | `--long` |

Each row ran twice, with acquires that are LDAR, LDAXR, CASA or SWPA and, for loads only,
with LDAPR. For four weaker rules, and for
LDAPR also in exchanges, the first size is enough to find a program without one order. The model has no
fences and no dependencies between operations; both could only forbid more.

### What the test left out until a review

`litmus.py` did not look at executions in which a plain store came after a write that its
thread had not seen, because `write` asks for that, nor at those in which a load
had left its word loose, because the contracts forbid what comes then. But the contracts are proved for
steps that are in one order, so this took for granted what was to be shown. It hid three
things that AArch64 does:

- A thread stores to `x` and then writes to `y` without a release (or with only an
  acquire after a relaxed store). Another one takes `y` and exchanges `x`, and gets the old value.
  `write` left nothing loose (`verification/counterexamples/plain_store.rs`).
- A thread knows the value of `x`, loads it once more without an acquire, and writes to
  `y`. The load may still find what somebody wrote who had seen `y`. `read` left nothing
  loose if the value was no news (`late_load.rs`).
- An exchange with an acquire made up for an earlier relaxed store to its word, as above.

Verus accepted a false statement for each. No shipped proof was false by this: the words of the
barrier with such stores are read only by threads that come after a later release. But no
proof said so. Now the test leaves out nothing, and the three stores of a barrier release.

## What a library of views can take over

| part of M8 | by views |
|---|---|
| each thread keeps the condition: at 7 writes without a release in 4 objects, read from the source until now | yes: what a thread left loose is a part of what `Eyes` say about it, and a requires clause asks for it |
| a call keeps it as a whole, also where one part of it calls another | yes: `Eyes` come once in a call and go through all of it |
| the condition holds from one call to the next | in part: that a call ends without a word adrift, on a barrier with none loose, is in the contracts. That the next one may begin so is a promise of the entry (`comer`, `comer_at_rest`) |
| if all threads keep it there is one order | no: this stays an assumption about the machines. Views only restate it |

Beside M8, a view can also carry the right to plain memory from a release to an acquire
(M3, and with it M10, A3 to A5): the right is usable only for a thread that has seen what
its last owner had seen.

## Trial 1: the condition as a requires clause

`Eyes` of `velc-lock/src/seen.rs` got a second fact beside what a thread has seen: which
words are `loose` for it. Each operation says what it does to that, and asks for `ready`
if it writes. It is in the shipped sources of the mutex, the barrier, the condition, the spin lock
and `vm.rs`.

- All writes without a release (7 then, 4 now) are checked by Verus and no longer by a
  reader. Of the 35 steps 32 have `Eyes`. The other 3 are at the words of a waiter: two
  counts that have to release and acquire, which their contracts ask
  for, and a load with an acquire. These cannot break the condition.
- Ten wrong versions (`verification/mutants.py`) are refused now: two relaxed swaps, a
  relaxed load before a write, and weaker orders in the barrier, in the count of
  the waiters, in the unlock of a mutex, and at the words of a waiter of a condition.
  Verus accepted every one of them before.
- No axiom and no trusted function is new. The contracts of nine trusted ones say more,
  so the trust in them grew by the meaning of `loose`. What is left of M8 is one
  sentence about the machines, with a test of the models, and the begin of a call.

This was wrong until a review: `my_eyes` gave new `Eyes`, with nothing loose, to
any proof at any moment. So the clause could be passed by with one line, and a program with
load buffering was proved never to do what AArch64 does
(`verification/counterexamples/load_buffering.rs`). In the shipped code new eyes came in the
middle of a call at the count of `vm.rs`, and at the mutex that a waiter gives back and
takes again. All writes there release or acquire, so no proof was false. Now:

- The only source of `Eyes` is `comer`, which is `unsafe`: once in a call from C, together
  with the token that says that the thread is one (`Present`). `static.py` refuses a use
  anywhere but in an entry, and a second one in a function. `comer` says that no word is adrift, and not
  that none is loose, as the unlock of a mutex leaves its word loose.
- The barrier marks its gate with a relaxed exchange, so it needs calm eyes at the begin.
  It gets them from `comer_at_rest`, and its entry proves that a call ends with calm
  eyes.
- Not proved: that the code between two calls leaves nothing adrift on words of a proof
  (all of these are changed only by functions with `Eyes`), and a handler of a signal that
  interrupts a call and makes another one, which begins as if the first one had ended.
  Of the functions above POSIX lets a handler call none.

| | before | after |
|---|---:|---:|
| trusted places in the ledger | 6861 | 6860 |
| lines of the sources: `velc-lock` and its first users | | +77, -30 |
| lines of the sources: the condition | | +103, -67 |
| work of the prover, barrier unit (`rlimit`) | 5.32 M | 5.39 M |
| work of the prover, mutex and condition unit | 17.42 M | 17.78 M |
| object code (thread_sync_extra, wait, thread, linux on AArch64) | | the same bytes |

## Trial 2: rights that go with a view

`verification/weak/view` is a crate of its own and no part of the library. `At<T>` is a
right with a mark of what its last user had done. Only a thread that has seen the mark
opens it, and that takes a release and an acquire on the way. Two examples: a plain lock
word with data behind it, and the start gate of a thread, for which the child is proved
to find the record as its parent wrote it.

- One axiom is new, `mark`: a write to a word that no program has. It means "happens
  before" of C11 (5.1.2.4 of the standard), and the test "message passing" of `litmus.py` refutes it for relaxed
  orders. All else follows from what `seen.rs` says already (M4).
- `check.py` has the refused versions: a relaxed order in place of each release and of
  each acquire, the knowledge of another thread, and an open gate without a record.
- 166 lines without comments, 52 items with those of the included files.
- Limit: Verus lets a thread put a bare `PointsTo` into an invariant, without `At`. So the
  proof holds only as far as a reader checks that every right goes in as an `At`. A type
  of our own for rights could close this, but it would be one more trusted thing.

## What follows

- Trial 1 is worth keeping, and is in all proofs with several words now. It adds no trusted
  item and costs under 3 % of the work of the prover.
- Trial 2 stays a trial. In the library it could replace the part of `open` in
  `locked.rs` and `guarded.rs` (M10, A3), of `Drawer` and `Berth` (A4, A5), and of the
  memory of waiters (M3) that speaks about orders. For that the proof of the lock has to
  take `Eyes` along, in the 14 units that include it, to replace a
  statement that `orders.py` already tests by an axiom of the same kind. That is little
  gain for the work. It pays for new code with plain memory behind a word.
- A full view library with an invariant for each word (as in iRC11) is not worth it. Its
  rules rest on RC11, which AArch64 and rustc do not keep for relaxed operations, so one
  order would again be an axiom, and a false one.
