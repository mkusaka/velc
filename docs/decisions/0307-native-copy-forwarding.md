# 0307: Check the emitted bcopy and mempcpy forwarding

**2027-01-03 · Adopted**

Musl 1.2.6 forwards `bcopy(s,d,n)` to `memmove(d,s,n)` and returns
`memcpy(d,s,n) + n` from `mempcpy`. Reuse the existing emitted callee proofs,
not an unchecked source-level forwarding step. This checks the two distinct
wrapper owners in their own artifacts. A static application may still
supply a replacement; the owned callee claim does not extend to it.

Scout 53340070713 found a three-move tail branch on both CPUs. `mempcpy`
saves the two addends across the call and restores its ABI frame. x86-64
uses RIP-relative GOT bindings in both DSOs; AArch64 uses immediate branch
targets. The wrapper check decodes argument identity and the returned sum
and checks those bindings separately, including the exact archive symbol.
Its frame proof is conditional on a native ABI stack disjoint from the
byte ranges. Result and termination compose with I15/V3/V14; there is no
new Rust pointer-safety or provenance claim.

Test a wrong incoming operand and wrong sum at the decoded obligations.
Also refuse a wrong relocation, branch or GOT target, an extra archive
index name and a moved dynamic export. The guard fixture exercises both
overlap directions, coincident pointers, zero counts and the destination
end in pinned static and same-PIE runs. Keep all emitted objects unchanged.

Adopted with run 53342072974: full Verus, the refused wrong operand, sum, frame,
relocation and binding, and 32 guarded cases on each CPU; objects identical.
