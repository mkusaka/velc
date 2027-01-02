# 0316: Check the callees' native register frames

**2027-01-03 · Adopted**

Extend the existing emitted-code checks for `memcpy`, `memmove`, `memset`
and `memcmp`, rather than asking the forwarding proofs to assume their
ABI frames. The Arm lifts only admit writes to scratch registers. The
x86 lifts either forbid a callee-saved write or track the spill and
restoration through return. Check the x86 cold detector on every bound
archive and DSO path: both emitted shapes restore RBX across CPUID,
use one private stack word around the bound register-only XGETBV leaf,
and release that word before return. This leaves I17's CPU feature and
cache premises in place, not the detector's ABI preservation.

Test a write to a callee-saved register in each callee lift and a missing
RBX restoration in the detector. In the forwarding checkers plant a
wrong relocation symbol without changing the instructions, and a
register clobber without substituting the callee. Keep the static linker's
binding of the indexed archive relocation and the x86 DSO loader's
relative GOT installation explicit in V14–V16.

The detector frame decoder accepts only reviewed encodings. If the
compiler changes them, review the new store, call and return effects
before adding a shape. This does not establish Rust provenance or cover
replacement bodies. No runtime source changes.

Adopted with run 53350877863: full Verus, the emitted checks with every refusal
above and the native frames on both CPUs; objects identical.
