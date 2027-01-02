# 0225: Bound the forward branches of three AArch64 quad entries

**2027-01-02 · Adopted**

After the six straight-line quad leaves, the next native family gains
three Arm termination rows: `__fpclassifyl`, `fminl` and `fmaxl`. This
exceeds the next eligible one-body safety group (two rows). Large
Kani-result cohorts still depend on kernel or callback return; they are
not a source of unconditional termination claims.

Check both actual public providers as in the straight-line group. The
reviewed nonbranches touch only registers, preserve X30 and advance one
word. Decode the signed, word-scaled immediate of each B.cond, CBZ/CBNZ
and TBZ/TBNZ; for either condition outcome the successor must be later
and inside the body. No accepted instruction can call out, access data
memory, update X30 or branch indirectly. The number of words remaining
strictly decreases to an ABI return, with maximum bounds 19, 49 and 49
words respectively. Replacing an actual classification branch with a
conditional self-loop or a target just beyond the function must be
refused in both emitted images.

V11 assumes the reviewed AArch64 instruction semantics and a native
AAPCS64 call. The inputs are by-value bits, so no limit, null pointer,
alias, operand class or rounding assumption narrows valid C calls. This
checks only termination, not binary128 classification or selection
results, and does not cover the other quad routines. Compare every
product byte to the exact step-127 base `0b901f4a` on both CPUs and all
x86-64 profiles.
