# Shared finite floating-point mantissa append

The real little-endian mantissa update used by the binary32/64/80
parsers and ratio scaling now verifies the whole multiword operation.
For radix 2^64 limbs, the original prefix value times the input base
plus the new digit equals the output prefix value plus any returned
overflow limb at exactly the next radix position. When room exists
the carry is appended and there is no overflow limb. Words outside
the resulting prefix remain unchanged. This composes the actual
product and carry-split arithmetic with a per-iteration prefix invariant.

The caller still owns the live limb-count invariant and capacity
selection. The theorem covers exact discarded carry when full; it
does not independently prove that all parsing workloads fit or that
all binary floating modes are correctly rounded. The unchanged pinned
musl default-policy and independent rational IEEE-policy gates remain
separate, with finite hex cross-limb probes for narrow and wide fronts.
A real mutant dropping a carry even when room exists was accepted by
the prior module verifier and is rejected by the new postcondition.
