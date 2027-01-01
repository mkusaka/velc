# Pending: Record the exact x86-64 rand_r result

**2027-01-01 · Adopted**

Pinned musl 1.2.6 updates the caller's seed to `(1103515245 * old +
12345) mod 2^32`, applies its four unsigned XOR/shift tempering steps,
and returns that word shifted right by one. The executing C entry asserts
both the new mutable seed word and the returned value over the checked
recurrence and tempering functions. I1 is the caller's live initialized
exclusive `unsigned int` word. The native type is 32 bits on both targets;
there is no erased parameter and no global state or atomic premise.

The AArch64 result already has a complete Kani verdict and is not a new
promotion. Wrong return and wrong stored seed must separately fail the
postcondition; compare both updated seeds and outputs with pinned musl.
There is no progress or publication claim about `rand` or `srand`.
