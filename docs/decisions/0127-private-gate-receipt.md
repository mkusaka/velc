# 0127: Pass the list of a private condition on through its gate

**2027-01-01 · Adopted**

The proof of private conditions kept the list of waiters in the invariant of
the gate and asked only that the order of the exchange was an acquire, and that
of the swap a release. It did not say which release an owner had read. Now the
free gate holds the list, the rights to its nodes and the nodes of leaving
waiters at its last write, as the owner words of
[0115](0115-file-word-handoff.md) and
[0125](0125-reader-writer-release-sequences.md) hold their slots. A new owner
opens them only with the receipt of an acquire that read that write, on the
first attempt and after a wait alike. The mark of a waiter changes a gate that
is owned, so it moves nothing.

The operations of the gate take `Eyes`, not a `Transfer`. The contracts of
`exchange` and `swap` in `seen.rs` therefore state the receipt of the last
operation as a fact about `Eyes`. No argument is added, which 0115 found to
change objects. The first draft let a thread put a right at its last release
even if it got or used that right after the release. A `Staged` right closes
this: it is set aside before the operation, does not come back, and matches
only the receipt of an operation that began with the same `Eyes`.

There is no new external body and no new assumption. The two contracts say
more, under M2 and M3, with one new uninterpreted function. musl 1.2.6 relies on
the same order: its lock of a private condition takes the word with `a_cas` and
frees it with `a_swap`, which order at least as much. That a condition begins
with an empty list at its first write is still the promise of the caller (C1).

The wrong versions claim that the receipt read an older write, put the list at the
write before the release, set it aside only after the release, and weaken either
order. In the exit of the gate the history of the lock is hidden: without that, in
an earlier draft, the version with the older write used up the solver limit first.
See [0118](0118-mutant-margin-option.md).

This does not cover the words of the waiters
([the door](0128-private-door-receipt.md)), the count of leaving waiters,
their common order with the gate (M8), or the data of the program. The same
receipt for the plain mutex was tried on an earlier base and is not part of
this. Revisit the receipt if an operation is added that frees the gate without
a release swap.
