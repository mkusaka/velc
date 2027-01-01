# 0139: Require ownership to install the initial publication

**2027-01-01 · Adopted**

`At::initial` used to accept a shared borrow of a word permission. The only
caller, `gate_state::open_gate`, owns that permission before placing the word
and the list together in the invariant. Require the tracked permission by
value and give it back unchanged with the first publication. The history
must still contain only its initial write. A shared borrower cannot call the
constructor by moving the permission out of a reference.

The `wait:open_gate` wrong version tries that move; it must fail at the edited
function with the move-out-of-borrow diagnostic, not a solver timeout or
other failed obligation. This is a proof-only ownership restriction. It
adds no runtime check, assumption, or instruction to the musl-compatible
word protocol. It does not claim a separate receipt for word creation.
