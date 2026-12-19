# Pinned C99 binary80 inverse tangent
The configured musl Moshier source performs the formula in binary80,
with owned atan2l and logl. CMPLXF then narrows both lanes to binary32
before widening to the ST0/ST1 binary80 return ABI. catanhl rotates
before the call and reverses the rotation afterwards. Neither function
is a host or whole-input narrowing wrapper. The finite witness
catanl(2^-200+i0) loses its positive real part, unlike mathematical
atan(2^-200), which is strictly positive. No full binary80 accuracy or
machine-checked arithmetic/ABI is claimed. Four modes, three x87
precisions, flags, errno, signs and payloads are compared by the
native matrix. No pinned named stock driver exists for either symbol.

The native negative keeps the tested real lane at binary64 instead of
binary32. The ordinary same-object witness must then reject nonzero
`2^-200`. This is a machine behavior check, not a Verus proof.
