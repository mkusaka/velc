Native binary80 exp10l/GNU weak pow10l alias using the actual pinned
modfl/x87 exponent admission, generated 31-word binary80 table,
owned exp2l and direct owned powl fallback. The real table index call
is checked by Verus for all integer inputs; admitted [-15,15] maps to
[0,30]. Raw branch selection, x87 arithmetic and flags are tested,
not formally proved. Four same-object native runs agree on 480,000
raw rows at all rounding and three precision controls; both original
stock drivers pass silently. Independent high-precision diagnostic
observed 1,589/3,156 exact and at most four encoding steps per alias
in the tested PC64 finite subset, not a universal error bound.
