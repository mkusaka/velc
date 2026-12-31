# Use concrete callers for scalar, stateful and void contracts

The generic SMT replay could not give a returning countermodel or a
precondition witness for these entries. Use the pinned native Verus units in
scratch trees and build the caller's tracked slots from vstd allocations. For
mutex, barrier, queue, AIO, terminal and clock-ID calls, the fixtures match the
actual pointer/permission shape. The empty-result, scalar and zero-length
witnesses exercise only the stated path. No original contract is weakened.

Run `python3 verification/vacuity-callers.py --group GROUP --verus VERUS_DIR
--out SCRATCH` on native Linux. Each proof-map row must match its known body
or an explicitly named alias. Require successes for the exact witness names,
and the primary false-postcondition diagnostic for each isolated mutant.
For an entry with no postcondition, add a new false clause without changing
its body. This checks refusal, not the existence of an original result
specification. The fixtures also reject mismatched caller permissions where
there is an applicable control.

| Group | Native run | Concrete bodies per x86-64 / AArch64 | Wall |
|---|---|---:|---:|
| strings | 52913223385 | 5 / 5 | 28.7 / 93.3 s |
| gaps | 52913223385 | 14 / 13 | 61.5 / 174.0 s |
| scalar | 52913223385 | 28 / 28 | 68.5 / 235.6 s |
| dispositions | 52913223385 | 33 / 33 | 76.0 / 264.2 s |
| catalog | 52913223385 | 19 / 19 | 64.3 / 177.8 s |

These groups all passed before the dispatch's separate spin command failed
for a missing SDK argument. The times include native import verification.
The gaps retry uses a
separate wrong-output call with the valid permission premises to avoid
allocation solver noise; the earlier negative timed out and did not count.
The catalog group checks seven entries added to the latest proof inventory
and replaces twelve replay-only observations with concrete callers. The first
catalog run missed AIO's source dependency `velc-gate` and did not count for
the two AIO entries; the retry refused the mismatched AIO permission. Run
52912958650 refused all seven wrong results with unchanged postconditions,
including both the disposition and unchanged-on-error frame of mutex init.
Alias identities for the two wide locale names, nine legacy database names
and two thread equality names are tested separately, not double-counted as
additional Rust bodies.

Keep on demand. These checks do not prove POSIX argument validity, actual C
lifetime or thread ownership, ABI lowering, crypto correctness or strength,
or that each postcondition conjunct is necessary. The two legacy bit-buffer
calls are only Rust safety-precondition and false-clause checks. An initial
SMT implication check found no obvious production tautology in its supported
scopes; witness and rejection coverage is not a complete tautology search.
