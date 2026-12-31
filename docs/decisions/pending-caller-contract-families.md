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
| strings | 52874883397 (successful group) | 5 / 5 | 35.5 / 90.9 s |
| gaps | 52877185260 | 14 / 13 | 70.9 / 154.5 s |
| scalar | 52874883397 (successful group) | 28 / 28 | 78.8 / 226.7 s |
| dispositions | 52876311505 | 33 / 33 | 97.5 / 179.7 s |
| catalog | 52879069777 | 19 / 19 | 65.5 / 165.1 s |

Those times include native import verification. The gaps retry uses a
separate wrong-output call with the valid permission premises to avoid
allocation solver noise; the earlier negative timed out and did not count.
The catalog group checks seven entries added to the latest proof inventory
and replaces twelve replay-only observations with concrete callers. The first
catalog run missed AIO's source dependency `velc-gate` and did not count for
the two AIO entries; the retry refused the mismatched AIO permission.
Alias identities for the two wide locale names, nine legacy database names
and two thread equality names are tested separately, not double-counted as
additional Rust bodies.

Keep on demand. These checks do not prove POSIX argument validity, actual C
lifetime or thread ownership, ABI lowering, crypto correctness or strength,
or that each postcondition conjunct is necessary. The two legacy bit-buffer
calls are only Rust safety-precondition and false-clause checks. An initial
SMT implication check found no obvious production tautology in its supported
scopes; witness and rejection coverage is not a complete tautology search.
