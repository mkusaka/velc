# Whole-mantissa division by five in the finite overflow path

The live quotient/remainder operation processes radix-2^64 limbs from
most to least significant. Its proved invariant relates the already
processed suffix to the original suffix by Euclidean division. The
returned remainder is exactly in 0..4; removing zero high limbs leaves
the quotient's integer value unchanged, and backing words beyond the
original live width are untouched. This connects the assignment-suppressed finite decimal
overflow's divisibility test to the math it relies on. The theorem
does not cover the complete surrounding overflow policy or every
other mantissa operation.

The regression includes exact dyadic multiples expressed with a
decimal point, together with four nearby nonzero decimal residuals,
positive and negative, across all four rounding modes. An actual
baseline mutant that forces its remainder to zero passed the prior
module proof; the new whole-number contract rejects the same behavior.
An assignment-suppressed scanf conversion has no destination object; it
exercises this exactness route without converting into an unrepresentable
C floating object.

On the covered native inputs the old mutant suppressed FE_INEXACT in
2,560 rows; the result bits, input extent, and errno did not change.
