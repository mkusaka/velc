# Exact finite binary32/binary64 decompositions

The checked return contracts on the production split functions now state
numerical identities, not just mask and shift relations. Their reference
model decodes IEEE magnitudes as integers in units of the least positive
subnormal: 2^-1074 for binary64 and 2^-149 for binary32. All finite inputs
are representable on their format's lattice. The proof attaches to the
same return tuple used by each C ABI wrapper.

* frexp/frexpf: every finite returned fraction and exponent reconstruct
  the input exactly, using equality after cross-multiplying by a power of
  two for negative exponents. Every nonzero fraction has magnitude in
  [1/2,1), proved after treating subnormal and normal inputs separately.
  The original sign, and both signs of zero, are kept independently of
  the unsigned lattice. Both zeros store exponent zero.
* modf/modff: the integral output is the integer quotient of the input
  magnitude by one, times one; the fractional output is the exact
  remainder, in [0,1) in magnitude. The two magnitudes sum exactly to
  the input, and each output retains the input sign. This yields
  truncation toward zero, including signed zeros. The proof uses exact
  mask/modulo equivalence, scale composition and Euclidean
  quotient/remainder uniqueness.

The arithmetic model is exact; it does not require floating estimates
or exhaustive tests. All additions are specifications and proofs erased
by ordinary Rust compilation, with no changes to the executable branches.
Machine transport and valid C pointer stores are not formalized here.
Nonfinite payload, errno and hardware status behavior are retained by
the existing executable and evidence, not inferred from the finite
integer model.
