# One order for several atomic words

M8 in [assumptions.md](assumptions.md) says when the steps on several words can be put
in one order. This page says what that covers, what a library of views can do about it,
and what was tried. `verification/weak/litmus.py` checks the statements about the memory
models; it needs only Python.

## What is assumed, and where

Verus lets a proof open an invariant around one atomic operation, as if all threads took
turns. For relaxed operations that is an assumption: there has to be one order of all
steps that keeps the order in each thread, the order of the writes to each word, and puts
each read after the write that it reads. The kernel is in it, too: a thread sleeps only if the
word has a value at that step (F1), so no later write to the word may come before. One word always has
such an order (coherence).
Several words need it if one proof ties them together. That is so if they are in one
invariant, and also if ghost state goes from one invariant to another.

| object | words | tied by | atomic steps in proofs | writes without a release |
|---|---|---|---:|---:|
| mutex | `held`, `waiters` | one invariant | 6 | 1 |
| barrier | `gate`, `arrived`, `phase`, `leaving`, `entering` | one invariant for three, the desk for the others | 14 | 1 |
| `vm.rs` | `inside`, `waiting` | one invariant | 6 | 0 |
| condition | `gate`, and the words of each waiter and signal | the content of the gate and the shares, which go between three kinds of invariants | 10 | 1 |

The first three were named by M8 before. The condition was not, since each of its invariants has
one word. The other objects (lock, stream lock, reader-writer lock, once, spin lock) have
one word each, and need no rule: `litmus.py` tries them with the kernel and any orders. The semaphore has
two words and uses `SeqCst` only (M1).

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
- AArch64 and x86-64 give it if each thread keeps the rule below. So the
  condition comes from the machines and not from the language, and it also needs the
  compiler not to move operations over an acquire or a release. C11 forbids most of that,
  but not that an acquire comes before an earlier release of its thread to another word.
  AArch64 keeps these two in order for LDAR, LDAXR, CASA and SWPA, and not for LDAPR:
  `litmus.py` finds a program that breaks with it (`early`). rustc makes the exchanges from
  the first kind, and LLVM moves no atomic operation over another one that is ordered.
  `verification/acquires.py` looks for the other kind in the library that is built.

M8 stated the condition for exchanges only until now. That was too weak: a relaxed load before a
store to another word is enough to lose the order. `litmus.py` finds the example.

The rule: a write *releases*, or it is an exchange with an acquire that finds a 0 while no
other word is *adrift*. A word is adrift for a thread that loaded it without an acquire, until
the thread makes a write with a release. A futex wait must expect a nonzero value
unless its caller explicitly opts in and proves `Permission.relaxed()` is empty.
The barrier phase is such a word: all its writes are Release stores. The exception
does not apply to a word used with acquire-only exchanges.

- A thread needs the second kind as soon as its calls and the parts of a call share one
  pair of `Eyes`: it gives a mutex back with a release and takes the next one with an acquire.
- The 0 is there for the kernel. AArch64 does the load of such an exchange before all later
  steps, but others may see its store after them. Another thread that writes to the word comes after
  the store all the same. The kernel only loads, so it may find the value from before the exchange. If
  that is 0, no thread sleeps for it. Each lock here is free at 0, so taking it is
  such an exchange.

The stores to `arrived` at a barrier release more than the machine needs, since they are read after a later
release only; that is kept, because a rule without an exception is worth more than the instruction.

### Why this is enough on AArch64

Take a cycle in the order of each thread, the order of the writes to each word, from each
write to its reads, and from each compare of the kernel to the later writes to its word. It goes from
thread to thread by a write that another thread reads or writes over, or by a compare that comes before
the write of another thread. So it is made of pieces in one thread that begin with a step `a`, which comes after
a step of another one, and end with a step `b`, which comes before one. If in each piece `b` is ordered after `a` in
"ordered-before" of the architecture, the whole cycle is in there, which the architecture excludes.

- `b` is a step of the kernel: Linux has a full barrier before the load, so it is after all steps of its thread.
- `a` is a step of the kernel: after a compare Linux takes a lock or returns, and after a look for
  sleepers later stores depend on what it found.
- `b` releases: it is after all steps of its thread, `a` among them.
- `b` is on the word of `a`: it comes later in the order of the writes to that word.
- `b` is an exchange on another word, with an acquire. If `a` acquires, or is a write with a release, `b`
  is after it (the second is where LDAPR would not do). If `a` is a load without an acquire, its word is not
  adrift, so there is a write with a release in between, and `b` is after that one.
- `a` is an exchange with an acquire only, and comes after a write of another thread. Take the write whose
  value `a` found. If it is of another thread, that comes before the load of `a`. If it is of this one, the
  piece begins at that write: it released, or was an exchange, and the load of `a` is after both.
- `a` is such an exchange and comes after a compare of the kernel in another thread on the
  exchange's word. A compare that enqueues there cannot expect 0, so it did not find
  the 0 that `a` found. There is a write between them, the one that `a` read or an
  earlier one, and the case is the one before. For the opt-in barrier phase this case
  cannot arise: there is no acquire-only exchange on that word.

A relaxed store would not do in the last two cases: an acquire of the same word may
take the value from it while no other thread has it. So `write` asks for a release.
This is an argument on paper about the model, and `litmus.py` is a test of it.

### How far the test goes

`litmus.py` makes the programs of a given size that keep the rule, each with the weakest
orders that it permits, since a stronger one allows no more executions. It lists all
executions that the model of AArch64 allows and looks for one without a single order. It finds none. So
the rule is supported by an exhaustive search within the bounds below. It is not proved:
nothing is shown for larger programs but by the argument above. Two programs that differ only in the names
of the words or the order of the threads count once.

| threads | operations in each | words | kinds of operation | programs | run |
|---:|---:|---:|---|---:|---|
| 2 | 2 | 2 | load, store, exchange, sleep, wake | 5256 | always |
| 2 | 3 | 2 | exchange, sleep | 11772 | always |
| 2 | 3 | 2 | load, store, exchange, sleep, wake | 747360 | `--long` |
| 3 | 2 | 3 | load, store, exchange, sleep, wake | 960396 | `--long` |
| 2 | 3 | 3 | exchange, sleep | 44712 | `--long` |
| 4 | 2 | 2 | exchange, sleep | 41211 | `--long` |

The first and the third row ran also with LDAPR for the loads with an acquire. In programs of exchanges alone that
is the same computation, as an exchange never has it. With LDAPR in the exchanges, too, and for each of five
weaker rules (relaxed exchanges, an acquire that finds any value, one with a word adrift, relaxed stores, loads
left out) the first size is enough to find a program without one order.

Two more searches are for objects that do not use the rule: one word with any orders (325 programs, and 7875 and 2925 larger
ones), and two words with SeqCst only, where a load says that it found the present value, as the
proof of the semaphore does (1056, 65792 and 22880). The last one needs that a wake comes before a later load. The kernel
branches on what it found and returns with ERET, which acts as an ISB.

What the search leaves out:

- An exchange that fails. It is a load that says nothing about others, so it can be
  anywhere; but no program in the search has one.
- Operations of different sizes on one word. The library has none on these words.
- Fences and dependencies of the program itself. Both could only forbid more.
- The inside of the kernel. A sleep is taken as Linux says: announce the waiter, full barrier, compare, all
  under a lock that who finds the waiter takes, too.

`herd7` agrees where it was asked, with the model of Arm itself: two exchanges `x` and `y` of one thread,
and another one that loads `y` with an acquire and `x` behind a full barrier.

| `x`, `y` | acquire, relaxed | acquire, acquire | SeqCst, relaxed | SeqCst, acquire | acquire, release |
|---|---|---|---|---|---|
| the new `y` and the old `x` | allowed | allowed | allowed | forbidden | forbidden |

### What was wrong until two reviews

`litmus.py` did not look at executions in which a plain store came after a write that its
thread had not seen, because `write` asks for that, nor at those in which a load
had been late, because the contracts forbid what comes then. But the contracts are proved for
steps that are in one order, so this took for granted what was to be shown. It hid three
things that AArch64 does:

- A thread stores to `x` and then writes to `y` without a release (or with only an
  acquire after a relaxed store). Another one takes `y` and exchanges `x`, and gets the old value.
  `write` said nothing of that (`verification/counterexamples/plain_store.rs`).
- A thread knows the value of `x`, loads it once more without an acquire, and writes to
  `y`. The load may still find what somebody wrote who had seen `y`. `read` did not call it
  late if the value was no news (`late_load.rs`).
- An exchange with an acquire made up for an earlier relaxed store to its word, as above.

Verus accepted a false statement for each. No shipped proof was false by this: the words of the
barrier with such stores are read only by threads that come after a later release. But no
proof said so.

The second review found that the kernel was not in the test. The rule was wider then: an exchange with an acquire
could find any value, and one without could follow it. A thread could make `x` 1 by an exchange with an acquire and
then tell it by `y`. Another one that found `y` set asked the kernel to sleep while `x` is 0, and Verus proved that
it never sleeps (`late_sleep.rs`). It may, by the table above. Again no shipped proof was false: every such exchange took a
free lock, for which nobody sleeps, but for the mark at the gate of a barrier, whose thread writes
nothing before it sleeps itself. Now:

- `ready` in `seen.rs` is the rule above. `kernel_wait` normally requires a nonzero expected
  value. The phase futex now explicitly opts in to waiting on 0 with an empty
  `Permission.relaxed()` set, which rules out the delayed exchange in this example.
- The door of a waiter at a condition was closed at 0 and open at 1. It is the other way around now.
- The mark at the gate of a barrier releases. On AArch64 with 4 cores a round of 2 to 4 threads takes as
  long as before (medians of 41 runs each: between 0.1 % less and 0.2 % more, inside the noise).

## What a library of views can take over

| part of M8 | by views |
|---|---|
| each thread keeps the condition: at 7 writes without a release in 4 objects, read from the source until now | yes: what is adrift for a thread is a part of what `Eyes` say about it, and a requires clause asks for it |
| a call keeps it as a whole, also where one part of it calls another | yes: `Eyes` come once in a call and go through all of it |
| the condition holds from one call to the next | in part: that a call ends without a word adrift is in the contracts. That the next one may begin so is a promise of the entry (`comer`) |
| if all threads keep it there is one order | no: this stays an assumption about the machines. Views only restate it |

Beside M8, a view can also carry the right to plain memory from a release to an acquire
(M3, and with it M10, A3 to A5): the right is usable only for a thread that has seen what
its last owner had seen.

## Trial 1: the condition as a requires clause

`Eyes` of `velc-lock/src/seen.rs` got a second fact beside what a thread has seen: which
words are `adrift` for it. Each operation says what it does to that, and asks for `ready`
if it writes. It is in the shipped sources of the mutex, the barrier, the condition, the spin lock
and `vm.rs`.

- All writes without a release (7 then, 3 now) are checked by Verus and no longer by a
  reader. Of the 35 steps 32 have `Eyes`. The other 3 are at the words of a waiter: two
  counts that have to release and acquire, which their contracts ask
  for, and a load with an acquire. These cannot break the condition.
- Ten wrong versions (`verification/mutants.py`) are refused now: two relaxed swaps, a
  relaxed load before a write, and weaker orders in the barrier, in the count of
  the waiters, in the unlock of a mutex, and at the words of a waiter of a condition.
  Verus accepted every one of them before.
- No axiom and no trusted function is new. The contracts of nine trusted ones say more,
  so the trust in them grew by the meaning of `adrift`. What is left of M8 is one
  sentence about the machines, with a test of the models, and the begin of a call.

This was wrong until a review: `my_eyes` gave new `Eyes`, with nothing adrift, to
any proof at any moment. So the clause could be passed by with one line, and a program with
load buffering was proved never to do what AArch64 does
(`verification/counterexamples/load_buffering.rs`). In the shipped code new eyes came in the
middle of a call at the count of `vm.rs`, and at the mutex that a waiter gives back and
takes again. All writes there release or acquire, so no proof was false. Now:

- The only source of `Eyes` is `comer`, which is `unsafe`: once in a call from C, together
  with the token that says that the thread is one (`Present`). `static.py` refuses a use
  anywhere but in an entry, and a second one in a function. `comer` says that no word is adrift.
- Not proved: that the code between two calls leaves nothing adrift on words of a proof
  (`verification/writes.py` finds the usual ways to write to one without a contract, and lists
  what it does not see), and a handler of a signal that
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

## A storage slot in the signed lock

`velc-lock/src/view.rs` specializes the trial to a direct handoff on one word.
The existing atomic contracts now attach a resource to the specific release
write and record the modification read by a successful acquire. `sleeping.rs`
uses this to put the storage slot back on unlock and to take it on both the
fast and the contended acquisition. For `Lock::with_storage`, the live-lock
boundary (C1) supplies the invariant for the particular slot named at
initialization; the initialized free word starts with that slot full. The
atomic contracts govern the steady-state release and reads-from step, not
that initial binding or the close/reopen boundary across fork (C9). No
fresh per-thread view or order across words is assumed for this handoff.

Allocator classes bind the slot to a typed pocket: the owner takes the cell
right out only with the slot, and unlock needs the slot with the right put
back. The raw bridge relates the right to the actual cell and the value left
behind by an exclusive Rust reference. `Locked` does not yet tie its data to
the slot.

The default-domain cell uses a second typed pocket in the same signed-lock
protocol. The catalog unit exports the gate with the domain initially absent.
`textdomain` checks out that ticket and returns it before the RAII unlock on
every path. The ticket records the stable published address and the current
terminated bytes, with a raw C string and copy boundary. Under the acquired
slot a relaxed reload of the address uses write-read coherence (M4); the
unguarded accessor does not grant a right to read the bytes concurrently.
The catalog's other state does not use the domain pocket.

The FILE owner word also uses the direct slot transfer. Both successful
nonrecursive acquisition paths take it; setting the waiter bit on a held
lock does not. A last automatic release deposits it on the release swap.
The slot records publication at the word, not permission to read the FILE
contents. Separate C calls and reset after fork still cross C3 and C5.
The independent depth and elision fields are not placed in the same order.

The gate of a private condition passes on the list of waiters and the rights
to their nodes in the same way. Its operations take `Eyes`, so the receipt
is a part of what these say, and no argument was added. The owner puts the
list aside before the release swap, and cannot get it back before an acquire
has read that swap.

The door of a waiter passes on its node in the same way, by a store and a
load. The word has two writes at most: the first one closes the door and the
other, a release, opens it. A load with an acquire that finds the door open
therefore read that store. The count of a signal and the word that decides
who a waiter belongs to have no such receipt, and joining any of these words
to the gate still needs M8.

The successive-release litmus in `verification/weak/litmus.py` enumerates the
executions of one program (three threads, two words, seven operations) with
its specified reads-from chain. The first release reads initialization, the
second owner acquires from that release and releases again, and the final
owner acquires from the second release. The reduced C11 and Arm models forbid
an old payload along that chain with both orders intact; weakening either
admits it. The Verus controls
weaken the fast or contended acquire or the release, skip depositing the slot,
try an older release's right, and try to share a thread's receipt.

## What follows

The reader-writer word needs release sequences as well as direct handoff.
The litmus tests fix one reads-from chain through three threads and two
words: one releasing RMW, an intervening acquire-only or release-only RMW,
and a final acquiring RMW. In each five-operation case, a relaxed payload
read can see the publication, but cannot see initialization unless the
release or final acquire is weakened. A separate six-operation control
replaces the middle RMW with a foreign relaxed load and store: C11 permits
the old payload in that case, though Arm forbids it for this chain. These
checks support the suffix effect used by the proof of the owner word: a
successful RMW keeps the start of the suffix, an acquire imports it through
the immediate predecessor, and a release records its own index. The crowd
invariant ensures the latest unlock is covered when a new share is given to
a reader or writer. No exclusive access to protected C data is claimed, and
the independent count of waiters is not in the owner-word order.

- Trial 1 is worth keeping, and is in all proofs with several words now. It adds no trusted
  item and costs under 3 % of the work of the prover.
- The general mark-based trial stays separate. The direct handoff above does
  not need `Eyes`; joining observations across words would. `Guarded` uses the
  slot for its typed state (A3); `Locked` still needs that link (M10). `Drawer`,
  `Berth` and the memory of waiters have their own handoff
  paths (A4, A5 and M3).
- A full view library with an invariant for each word (as in iRC11) is not worth it. Its
  rules rest on RC11, which AArch64 and rustc do not keep for relaxed operations, so one
  order would again be an axiom, and a false one.
