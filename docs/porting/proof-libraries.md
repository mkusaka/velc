# Proof libraries that were evaluated

A library is only added if it works with the pinned Verus, brings no trust that
is not reviewed, and leaves the shipped objects free of code we do not own.

## Vest: rejected for DNS messages

[Vest](https://github.com/secure-foundations/vest) at
`ed481bb379a65135a14a2637b2c04d43d66bfa4b` (version 0.2.4, MIT licence) has
verified parser combinators and a compiler from a format language to them.

| question | finding |
|---|---|
| Verus | It pins `1ce6a59b`, and in Cargo the `vstd` of 2026-11-22. With our `c2ee7483`, called without Cargo, `vest_lib` compiles without its proofs. Its full verification did not end within 550 s on a loaded machine, so it is not known whether all proofs pass. |
| `no_std` | Yes, without its default features. |
| trust in `combinators` | 28 `external_body`, most of them conversions of integers from and to bytes, one `assume_specification` and one axiom. No `assume` or `admit`. The ASN.1 part has one and three more. |
| trial | The lifetime, length and data of a resource record: the bounds verify with `c2ee7483`, on top of the library whose proofs were not run. |
| shipped objects | The object of the trial calls functions in the object of `vest_lib`, which contains calls of `slice_index_fail` and other panics. A second object, or a copy of the sources, would have to be shipped. |
| format | We found no combinator for a reference to an earlier part of the message. That is the part of DNS that can loop. musl's rules for damaged names, which velc must match, would need parsers of our own as well. |

The proof in `crates/velc-net_unit/src/wire_names.rs` is short, needs none of this
trust, and states the count of steps of musl. Look at Vest again for a format
without references that needs both a parser and a serializer.

## A `PCell` of vstd for the state behind a lock: works, not used yet

`crates/velc-lock/src/locked.rs` trusts `Inside`, `Locked::new` and `Locked::open`. In a trial with
`c2ee7483` the state was in a `PCell` of vstd and its `PointsTo` in the invariant of the lock.
Then these three need no trust: 7 items verify, and the proof refused all 8 wrong versions
of the trial. The trust does not vanish. It moves to two operations on the word with
fixed orders, Acquire to take and Release to give. The general `exchange` of velc with any order is not enough,
because the permission could pass through a relaxed one. Real use needs these two operations,
the permission in `State` of `shared.rs`, and a lock whose ghost state starts in `const fn new`. The
objects were not compared with those of the plain version: rustc alone does not compile the source of the trial,
because the macro of vstd removes the ghost function of a trait implementation (E0046).
