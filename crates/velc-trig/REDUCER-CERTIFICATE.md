# Large binary64 reducer workspace certificate

This concerns termination and scratch/table access for the precision-1
binary64 reducer, **not** a proof of trigonometric error or floating-point
result equivalence. It combines executable Verus integer planning proofs,
an integer-only full significand-interval certificate, and the arithmetic
refinement below (reviewed argument, not a mechanized SSE model).

## Exact distance certificate

For each exponent e = 20,...,1023, include **all** integer significands
M from 2^52 to 2^53-1, which is a conservative superset of the first
threshold bin. The certificate proves

    dist(M * 2^(e-52) * 2/pi, Z) > 2^-62.

It computes a fixed-point interval for pi using the exact identity
pi = 16 atan(1/5) - 4 atan(1/239) and alternating series remainders.
Every written term is rounded outward using integer division. The signed
first omitted term bounds the whole remainder. Inverting the enclosing
interval gives P/2^1700 <= 2/pi < (P+1)/2^1700; both end points agree
on the floor P and on all 66 original binary64 24-bit table limbs.
The latter are checked against the **actual Rust source**. The absolute
uncertainty after scaling any finite binary64 operand is below 2^-676.

For fixed exponent, put D=2^(1700+52-e). The approximated fractional part
is the modular progression ((M * P) mod D)/D. Rather than enumerating
M, compute exactly how many modular residues lie in the two outward
rounded intervals within 2^-62 of 0 and 1. The count of residues <c is
n minus the difference of the floor sums at offsets b+D-c and b:
adding that offset crosses an integer exactly when the residue is >=c.
The Euclidean floor-sum swaps integer lattice axes after reducing a
and b modulo D; its recurrence follows by counting the same lattice
points by columns or rows. The code also exhaustively checks threshold
orientation and endpoints on small grids. Every exponent's two-interval
count is zero. Run `python3 certify.py` to reproduce it.

## Executable refinement and budget

Let B=2^24; e0=e-23; v=max(0,trunc((e0-3)/24)); t=e0-24(v+1).
The three input words x_j are exact 24-bit nonnegative integers and
x=2^e0 * (x_0+x_1/B+x_2/B²). In the actual convolution q[i],
the word from the table multiplies x_j at ordinal v+i-j (nonexisting
words below 0 are zero). Hence the retained approximation is

    A_jz = sum(i=0..jz, q[i] * 2^t / B^i) modulo integers.

For v>0, terms with i<0 have scale at least 2^(t+24), an integer
multiple of 8 because t+24>=3. For v=0, such terms are absent. Each
q[i] comprises at most three products, with each integer factor < B.
Consequently the entire dropped suffix (including beyond the available
table) is < 3*(B-1)^2*2^t/B^(jz+1)/(1-1/B), below 2^-67 for jz>=4
and t<=2. Both per-exponent bounds are independently checked by the
same integer-only certificate.

The convolution and backward radix-SSE distillation contain exact
integers < 2^50. Multiplication by B or 1/B and by 2^t is exact;
split carries use truncation on nonnegative exact fractions and
are far within signed 32-bit (the trim-to-multiple-of-8 operation
correctly uses a *64-bit* truncating cast). The modulus-8 subtraction
and integer extraction preserve the fractional part. For t>0 the
top extracted radix word splits out integer bits; the bit masking does
not affect the represented fractional residue. In the upper-half case
the radix complement and optional subtract-a-unit carry implement
1 minus that residue modulo integers. These truncating and exact
dyadic operations are independent of the hardware rounding direction;
there is no subnormal intermediate in this part of the reducer.
The hardware radix/mask/bit-transport semantics are part of this
reviewed refinement, not discharged by Verus.

The computed residue's distance to the nearest integer cannot be zero:
the true distance >2^-62 and the truncated tail error <2^-67. Therefore
the branches which scan the distillation words when z==0 cannot see
**all** words zero. This guarantees that a search for a nonzero word
among iq[0:4] cannot run off its end when all above it are zero, and
the subsequent low-word scan when z==0 cannot run below index zero.

When the recomputation condition holds, z==0 and all iq indices >=4
are zero. Its residue is therefore below 2^t/B^(jz-4), using just
four low radix digits. If jz>=7 this is <=2^-70, and adding the
tail error is still <2^-62, a contradiction. The loop begins at
jz=4, only recomputes while jz<=6, and adds 1..4 words each time.
Thus its last jz<=10; forming one extra digit from a nonzero z can
increase it to at most 11. With jx<=2, workspace accesses are <=12;
table indices on recomputation <=41+10=51, all inside the actual
20-slot arrays and 66-word table. This relates the certificate's
bounds directly to the new executable Verus branch checking jz<=6,
its 4-word scan, and the unchanged 20-slot workspace.

The Rust guards remain as defensive errors. The documented inference
above depends on faithfully connecting each emitted SSE operation to
its specified exact dyadic effect and the integer traversal; there is
no `assume(false)`, unchecked indexing, host forwarding, or assertion
replacing the certificate. General end-to-end Verus/refinement of that
hardware sequence is still open. The numerical precision and exception
behavior have separately described differential tests.
