# 0087: Keep the default-domain cell behind the existing gettext lock

**2026-12-31 · Adopted**

`textdomain` shares a signed lock with the catalog unit. The catalog unit
owns the ELF symbol; the strong domain accessor and the domain pointer stay
in the textdomain unit. In particular, using a catalog directly must not
start linking the strong accessor instead of the weak fallback.

An independent atomic pointer view would justify the first publication but
would not cover later in-place changes to the same allocation. A second
runtime lock would change both the object bytes and the exclusion protocol
with catalog readers. Instead, initialize an erased pocket next to the
original lock word and let the existing signed handoff carry its slot.
An explicit final release merged Arm's return paths and changed the object.
A scoped update helper also changed the Arm return layout. Keep the original
RAII drop and check restoration on each return. Projecting its key is unsafe:
callers may neither move nor replace it and must restore readiness before
any drop. The adapter only projects the `ManuallyDrop` field.

The checked update borrows the ticket for this particular cell, keeps the
published address stable, and returns the old ticket on queries, long names,
and allocation failure. A successful copy records the new terminated bytes
and returns the ticket before releasing the word. A catalog operation can
pass the slot on without opening the pocket. Fork still pairs the existing
close and reopen; the model does not join separate C calls across a fork.

The raw boundaries remain the ELF import, the C string and malloc calls,
the supported errno write, the overlap-safe copy and first pointer store,
and the pointer load. The copy consumes the source span for its exact pointer
and extent. The matching allocation or recorded pointer provenance governs
the destination, so overlap remains permitted. The relaxed load under the lock uses write-read
coherence after acquiring the published ticket. The successive-release
case in `verification/weak/litmus.py` checks that premise under a fixed
reads-from chain, not a general theorem about atomics or raw C pointers.
The unguarded accessor returns an address, not a right to read its bytes
concurrently. Callers must synchronize reads and must not modify or free the
returned string (the `textdomain(3)` contract).

The independent Arm replay also checks the seven last-owner predicates with
pinned herd7 7.59 (record 0059). The full final-state listing in run
52874521276 timed out. For these cases use herd's `-speedcheck fast`: it
checks the same existential predicates instead of listing unrelated final
states. Run 52875658041 built in 63.73 s and reached a forbidden predicate in
9.19 s, but the old listing parser rejected `Never 0 0`. Keep its nonempty
listing check for normal cases. The last-owner checks instead require a
newest-value witness for each fixed chain, including the relaxed controls.
Validate each batch's exact report tags before combining the results.

Revisit if the exact object comparison, weak/strong archive extraction, or
wrong-version controls fail. The proof must not require a stronger order
or replace the overlapping copy with a non-overlapping one.
