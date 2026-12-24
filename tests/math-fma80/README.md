Native binary80 fused multiply-add, derived from the licensed pinned
FreeBSD/musl Dekker algorithm without narrowing or foreign libraries.
The integer exponent-spread operation is actually called by the x87
algorithm. Verus proves exact spread arithmetic within the range
returned by canonical finite nonzero binary80 frexp inputs. FPU
arithmetic, ABI, exception state and numerical policy remain native
tests, not mathematical proofs. No claim for unmasked traps or
unrestricted noncanonical inputs. The checked-in x87 source can be
recreated by the adjacent script using pinned compiler/build flags.

Same-C-object static/PIE comparison covers 480,000 native rows. The
original fmal driver exits one with a single identical diagnostic:
pinned round-to-nearest omits FE_UNDERFLOW at a subnormal transition.
The independent exact-dyadic oracle covers 1,716 finite nonzero PC64
results and finds 23 one-encoding differences against the ideal
(all in the sampled tiny/subnormal path). This is intended pinned
compatibility, not universally correct rounding or FP exception proof.
