# 0207: Keep errno-frame evidence tied to the store

**2027-01-01 · Adopted**

Batch M (`3323fb34`) gave `errno::store` and `errno::place` an empty
Verus invariant mask and put the frame update in the checked caller
`set_framed`. The old trusted-leaf model checked only the stored word.
The new Kani fixture stages the actual store body and exposes the erased
receipt and pinned frame update as bounded Rust values. Over arbitrary
32-bit starting counts, last values, errno values and neighboring words,
it checks the new value, the untouched neighboring words, a single frame
increment and the recorded operand. Separate wrong copies alter the store
operand, clobber the next word, forge the receipt or advance by two. The
projection does not model the Verus invariant system or prove C can mint a
frame: Verus checks the empty mask and the unbounded ghost update, and A9
and U3 still apply. The trusted-leaf workflow passed on both CPUs
(53213708344), including the expected assertion for each wrong copy.

The same commit introduced a generic `Frame::last`. The native ledger
walks unresolved specification names conservatively, so it attributed
that accessor to `search::kept` via the hash's sequence `last`, to
`temp::writable` and `temp::attempt` via the name's sequence `last`, and
to `wait::store_at` via the lock history's `last`. All four rejections
were false dependencies, not changed leaf contracts or invalid fixtures.
Rename the ghost accessor to `last_written`. The four original receipts
then match without renewing any digest or changing any native check.
The regenerated table, both-CPU native fixtures, and byte comparisons
against `cbf570b9` passed (53214295878).
