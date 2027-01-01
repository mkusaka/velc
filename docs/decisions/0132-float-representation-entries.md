# 0132: Prove the binary32 and binary64 representation entries

**2027-01-01 · Adopted**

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
53089926154/53089940636) stopped at the lower-crate source trust list. A
second trial stopped at the independent source token counts (Arm
53090506799/53090525530, x86-64 53090515625/53090533334). Both were before
checking the public contracts. The gates now record exactly the four H1
bodies and the ten unchanged linker attributes; no gate is bypassed.

The `suites core-object-pair` job builds the baseline and candidate with
native release flags and requires byte equality. Compared with step 111,
the whole Arm core matches (53090783638), as do the x86-64 default, SSE2
and AVX2 core objects (53090800152). The wrappers do not introduce an
out-of-line cast. The Verus/rustc object checks passed on Arm (53090773917)
and x86-64 (53090792605), as did the assembly checks (53091196765 and
53091204887).

Each target refused all 166 core mutants, including the ten new entry
postconditions (Arm 53091189042, x86-64 53090807802). Native callers pass
against musl (Arm ABI and math 53091468138, x86-64 math edges 53091213636).
The x86-64 audit, owned DSO callers and PIE checks also pass (53091568076).

The safety proof now reaches the ten public entries under H1. No result or
termination category changes and no verdict is lost. The value contracts
explain exact encoding and classification; flags and traps are outside the
model. No timing claim is made from identical objects. Revisit if the ABI or
representation operations change. Independent landing review and full
integration CI remain.
