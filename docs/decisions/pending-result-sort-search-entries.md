# Pending: Carry comparator and array loans through the C sort entries

**2027-01-02 · Trial**

The old engines checked sorted ranks and record permutations, but the
entries did not attach those results to the actual borrowed array and
callback. Move the caller loans to the entries; do not mint an `Answers`
token from an arbitrary raw callback address. The token speaks about the
actual key/context pair and one call. `qsort` uses the same hidden engine as
before, and its context still contains the original two-argument comparator.
An empty search or sort needs no array bytes. No sort callback is required
for fewer than two records or zero width. The search key can point into the
same array: the comparator may read both operands without changing a record.

I18 is the callback boundary: its read-only treatment of the records and
its return are not proved by libc. I19 conditions the order result and
search completeness, not the permutation. O10 binds the adapter address
and actual context; O11 binds the record swap to its checked byte windows.
Native caller checks and a swapped callback-argument control cover the
adapter. The verifier must also reject a changed context or return address.
This does not prove termination or side effects of arbitrary callbacks.
The initial trial could not prove the raw pointer aliases in the adapter and
could not assign to an unwrapped optional output in proof mode. Use explicit
`c_void` pointer types and a tracked output slot. The Arm Rust build also
identified an unused binding: the result is consumed only in proof mode.
Compare all importer objects before accepting the proof-only entry change.
