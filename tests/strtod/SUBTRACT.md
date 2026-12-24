# Decimal converter multiword subtraction

The live subtraction in the quotient selection loop of the shared
binary32/64 and binary80 decimal converter now establishes its complete
little-endian difference over the active width. Each word accounts for
both possible underflows (they cannot both occur), including the
incoming borrow. After trimming, the output value minus the final
borrow times 2^(64*used) is exactly the input value minus the right-hand
prefix value. All backing words outside the original active width are
unchanged. The x87 policy uses the same operation for distance from
halfway. This lemma does not prove the ordering/shift caller or a
whole-quotient/rational-to-float theorem.

The proof mutation discards the incoming borrow. The equivalent old
mutation verified before the theorem, but changed 328 of 5,600 native
decimal parity rows; the new loop invariant rejects the mutation.
The unchanged decimal and hexadecimal matrices compare result, input
extent, errno, and floating-point flags across all four rounding modes
in reference and native static executables and the same PIE.
