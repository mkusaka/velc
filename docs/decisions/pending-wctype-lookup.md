# Prove the shared wide-character classification path

**2027-01-01 · Trial**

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
original `Option::map` traversal and verify its closure. A changed class
mask or forwarded tag must fail its contract.

Decoding all 3,179 regenerated rows matches the previous intervals and the
published oracle digest. Native object baseline:
`efe97b03abf6192d9d05a0ecf033b388c887292fd716f6fa1491b3b64e09a5c3`.
`tests/wctype/smoke.c` and `tests/aarch64/gaps/characters.c` call `iswctype`.
