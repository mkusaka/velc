# Prove the binary32 and binary64 representation entries

**2027-01-01 · Trial**

The largest group with no safety gap other than its ordinary entry is in
`velc-math/src/core.rs`: ten names on both targets. They take only scalar
arguments; no pointer, validity range or aliasing precondition is needed.
The wrappers now check the handoff to the existing integer proofs and the
result as an encoding or classification. They keep the same C signatures.

The only new proof premise, H1, is exact representation transport. The four
inlined bodies use the existing Rust conversions; musl 1.2.6 uses the
same binary encodings in its union and sign-bit operations. The proof is not
a hardware or floating-environment proof. The trusted conversions are not
proved by their callers' result contracts.

The negative controls in `verification/mutants.py` change an operand or
result of each public entry and require that entry's postcondition to fail.
`tests/math-edges` tests the conversion boundary through native C callers.
The first native trial (Arm 53089917252/53089933016, x86-64
53089926154/53089940636) stopped at the lower-crate source trust check
before checking the entries. The four named H1 conversions now appear in both
source trust lists. Adoption requires matching native objects and passing
proofs and controls on both targets.
