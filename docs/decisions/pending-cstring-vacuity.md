# Use a real NUL allocation for five string-contract witnesses

The generic SMT replay gave no precondition witness for `a64l`, `wctype`,
`wctrans`, `__wctype_l` or `__wctrans_l` on either CPU. Construct one
initialized NUL byte inside a two-byte allocation, so the byte's one-past
address is representable in the caller model. The witness owns its
`PointsTo`, moves it into `caller::Cells`, lends it to the actual entry, and
returns the allocation using its original token. The `a64l` prefix length
is zero; the wide lookup's chosen extent must be zero because the first
byte is its terminator.

Run `python3 verification/vacuity-callers.py --verus VERUS_DIR --out SCRATCH`.
Native run 52870054545 proved all five Rust-contract witnesses and refused the
five false postconditions and both wrong-pointer calls on each CPU, in
38.0 s on x86-64 and 78.6 s on AArch64, including import setup. Run 52869463505
failed the lint gate because of generated fixture names; the corrected names
preserve the native compiler flags and the exact witness inventory.

Keep as an on-demand check. It does not check actual C caller storage or
locale validity, or the public weak aliases `wctype_l` and `wctrans_l`.
Those need a separate ELF identity check to share the audited bodies.
Do not replace concrete witnesses with SAT inferred from `unknown`: a
quantified two-function control completed in 0.22 s with the pinned Verus
SMT setting, but enabling Z3 MBQI only in the replay hit a 20.5 s wall limit.
Revisit generic replay if its timeout rate improves without dropping axioms.
