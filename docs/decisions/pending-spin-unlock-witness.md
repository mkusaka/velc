# Do not assume ownership to witness x86-64 spin unlock

The native verifier refused a false postcondition on the unchanged
`pthread_spin_unlock` body in x86-64 run 52877333885 (23.4 s including
imports). This checks rejection only. The original SMT feasibility replay
was inconclusive and no independent caller witness has been constructed.

The Rust contract needs a `Holder` connected to the same `Spin` invariant
and a `Comer` whose eyes saw the acquiring write. The live-spin and
caller-entry wrappers are trusted bridges, not independent constructors of
a verified held state. The acquire loop explicitly lacks a termination proof,
so a postcondition after that loop does not prove a caller can reach unlock.
Using `assume_new` for the tokens or borrowing the requires as an axiom would
make the witness circular.

Report this entry as rejected on the false-contract probe but unresolved on
precondition feasibility. Revisit with a verified constructor of the atomic
permission and caller state, or a verified finite uncontended acquisition
that returns the required ownership. Native ABI tests are useful separately,
not evidence of the ghost precondition's satisfiability.
