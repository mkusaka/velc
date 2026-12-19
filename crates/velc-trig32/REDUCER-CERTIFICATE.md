The binary32 precision-0 reducer has one 24-bit integer input limb.
For every binary32 significand M=2^23,...,2^24-1 and every large-input
exponent e=28,...,127, the integer Machin/floor-sum certificate proves
dist(M*2^(e-23)*2/pi, Z)>2^-30. It also checks all 66 actual source
limbs using alternating-series outward interval arithmetic. Run
python3 certify32.py. The exact same modular floor-sum approach is
used in the binary64 certificate, but with a distinct domain.

In the actual recurrence, e0=e-23, v=max(0,trunc((e0-3)/24)),
t=e0-24(v+1), B=2^24. q[i] is the single-limb product with table[v+i],
representing q[i]*2^t/B^i. Earlier terms are integer multiples
of 8 because t+24>=3 when v>0; if v=0 there are no earlier terms.
Products <B² and all radix carries are exact binary64 integers.
Converting only the trim-to-multiples-of-8 intermediate requires a
64-bit signed truncating integer, as implemented. The dyadic scaling,
integer modulus and complement preserve the residue modulo integers.
These hardware exactness/refinement arguments are reviewed, not an
SSE instruction model in Verus.

The omitted tail bound is (B−1)²*2^t*B^(-jz−1)/(1−1/B) < 2^-45 for
jz>=3, much smaller than the distance certificate. Thus the
represented fraction cannot be exactly zero. Recomputing at jz>=5
with the top contribution z and all iq indices >=3 zero would leave
only three low radix words: residue <2^t/B^(jz−3). Adding the omitted
tail would put the true residue within 2^-30, contradicted. The
binary32 Verus budget allows growth only when jz<=4 and asks for at
most 3 additional words, reaching jz<=7 (one extra nonzero digit can
use 8); the isolated implementation stays within its checked arrays.
A low-word search when recomputing cannot fail unless all words are
zero, which was excluded by the certificate. Defensive guards remain.
This is not a proof of approximation accuracy or unmasked exceptions.
