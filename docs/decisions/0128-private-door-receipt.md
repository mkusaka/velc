# 0128: Give a waiter its node back at the store that opens its door

**2027-01-01 · Adopted**

A signal returns the node of a waiter, and the token of the waiting thread,
through the word `ready` on the waiter's stack. The proof asked for a release
at the store and an acquire at the load, but it did not connect the memory
with the store that the waiter had read. After [the gate](0127-private-gate-receipt.md)
this was the other place where a list node changes hands in a plain signal.

A receipt of the last write does not fit: a load may be old. The contract of
`recalled` now names the write that the load found, unless a write without a
release put that value there. The history of a door settles the rest. It
begins with 1, and only one store follows, a release of 0. A load that finds
0 has read this store, and only then does the waiter open what the store
published. The signal sets the node aside before the store, as at the gate.

There is no new external body and no new assumption. `recalled` says more
under M7 and `store_at` under M3. musl 1.2.6 holds a waiter at a lock in its
node, the `barrier`. It opens that with `a_swap` for the first waiter and with
`a_store` for the next ones, and the waiter takes it with `a_cas`; these order
at least as much. That the word holds 1 when the wait
begins is part of what was already assumed about locals that were just made
(C8).

The message passing cases of `verification/weak/litmus.py` have two threads,
two words and four operations; with a relaxed store or load C11 and Arm admit
the old payload. The wrong versions put the node at the first write of the
door, set it aside after the store, claim that the load read the first write,
and weaken the store. Loom weakens the load in `once2`.

With the new facts of a door, the version of `count_out` that wakes at the wrong
count used up the solver limit on x86-64 before it was refused. That function
hides the history of the lock now, as in
[0118](0118-mutant-margin-option.md).

A waiter that gives up and still gets its node from a signal that found it
leaving takes it through the gate. The count that this signal waits for, the
word that decides between signal and waiter, a common order of all these words
(M8) and the wait of the kernel are not covered. Revisit this if a door can
open twice or close again.
