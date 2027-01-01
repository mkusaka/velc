# Prove the shared wide-character classification path

**2027-01-01 · Adopted with refusals**

Generate the existing packed interval bytes directly from the pinned musl
1.2.6 oracle. Check every interval's bounds, adjacency, mask, and case
deltas in Verus, then use that certificate in the executing `lookup`.
`iswctype` returns the selected mask bit as 0 or 1, including zero for
out-of-range codepoints, invalid descriptors, and unset bits. The proof
uses the unique covering row, not a second search implementation. No new
trusted body or C precondition. This group does not claim the locale or
alias entries.

The small static/condition probes (53138761499, 53139136663) rejected
unsuffixed proof literals and an insufficient Boolean conversion contract.
The numeric branches and a small certificate passed in 53139584882, but one
computation for the full table expired. Dividing the computation without
splitting the solver obligations still hit the limit (53139848346).
Separate 256-row obligations proved the full table with default limits
(53140108721). The first native jobs (53140678982, 53140684528) refused a
proof-only binding left unused by erasure. The next jobs (53141000440,
53141011827) exposed a table type and class specification outside their
allowed Verus visibility, and a native scheduling difference. Keep the
original `Option::map` traversal and verify its closure. X86-64 proved the
unit (53141353001) but direct `match` changed the native object
(53141359679). Keeping the closure and match shape of `Option::is_some_and`
restored byte equality in the x86-64 object trial (53142039193); the checked
form passed the small verifier trial (53142356003). The first lookup mutant
ran out of resources (53141765187); the new control returns a row for a
concrete out-of-range codepoint, where the contract demands `None`.

Decoding all 3,179 regenerated rows matches the previous intervals and the
published oracle digest. Native object baseline:
`efe97b03abf6192d9d05a0ecf033b388c887292fd716f6fa1491b3b64e09a5c3`.
`tests/wctype/smoke.c` calls `iswctype` across the full codepoint domain and
both built-in locales. The static x86-64 comparison passed (53142694345).

| Check | AArch64 | x86-64 |
|---|---|---|
| Native verifier, Verus and rustc objects equal | 53143112498 | 53142670304 |
| Whole objects byte-identical to the baseline | 53143119219 | 53142688759 |
| Lookup and classification wrong versions | 53143462360 (2/2) | 53142676149 (2/2) |
| Assembly audit | 53143731988 | 53142683121 |

Arm 53143731988 also passed the exhaustive static fixture against musl.

The pinned oracle regenerated the identical packed source in 53143165453.
That job also proved the first certificate chunk unchanged, then rejected
an inverted interval because that chunk's checked assertion evaluated to
false. The first script (53142741909) saw the same diagnostic but expected
a different spelling.

The first full work negative run with candidate pins (53148193057) reached
stale controls for the removed raw table and packing loop. Keep both
independent checks: corrupt a packed interval and require its Verus
certificate to fail without an object; corrupt a valid property index and
require regeneration from the pinned musl oracle to reject the table.
The release evidence checker requires both controls. The `compute_only`
rejection occurs before SMT and does not qualify for an SMT receipt
(53149839703). It has its own exact compiler status and diagnostic checks;
the existing SMT receipt gate is unchanged.
