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
| barrier | `gate`, `arrived`, `phase`, `leaving`, `entering` | one invariant for three, the desk for the others | 13 | 5 |
| `vm.rs` | `inside`, `waiting` | one invariant | 6 | 0 |
| condition | `gate`, and the words of each waiter and signal | the content of the gate and the shares, which go between three kinds of invariants | 10 | 1 |

The first three were named by M8. The condition was not, since each of its invariants has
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
  compiler not to move operations over an acquire or a release, which C11 forbids.

M8 stated the condition for exchanges only. That was too weak: a relaxed load before a
store to another word is enough to lose the order. `litmus.py` finds the example.

The condition `calm`: an operation that reads a word without an acquire leaves this word
*loose* for the thread. While a word is loose, the thread writes to other words only with
a release. An exchange with an acquire on the word ends this. A load that finds a write
which the thread had seen before leaves nothing loose.

## What a library of views can take over

| part of M8 | by views |
|---|---|
| each thread keeps the condition: at 7 writes without a release in 4 objects, read from the source until now | yes: what a thread left loose is a part of what `Eyes` say about it, and a requires clause asks for it |
| the condition holds from one call to the next, where a thread gets new `Eyes` | no, still read from the source |
| if all threads keep it there is one order | no: this stays an assumption about the machines. Views only restate it |

Beside M8, a view can also carry the right to plain memory from a release to an acquire
(M3, and with it M10, A3 to A5): the right is usable only for a thread that has seen what
its last owner had seen.
