# Prove the representable signed decimal result

**2027-01-01 · Trial**

`atoi`, `atol` and `atoll` accept leading C whitespace and an optional
sign, then consume the maximal decimal digit prefix. The mathematical
value is zero if there is no conversion. The public contract now relates
that value directly to the C result when it is representable in the
selected signed type. The existing musl-compatible narrowing outside
the C-defined range is unchanged; it is not a new caller condition.

The proof converts the live scanner residue to the mathematical signed
value, including each signed minimum. Flip the actual return operand at
each entry and require the result to fail. Use the existing integer
fixtures and prove/compare both CPUs at the combined result-E tip.
