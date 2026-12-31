# 0075: Model both x86-64 decodings of the emitted bit scan

**2026-12-31 · Adopted**

**Decision.** Use the small checked decoder and pinned CI Z3 used by the
other assembly checks. Separate local SIMD equality lemmas (QF_BV) from
routing and induction (integer residues modulo the machine word size).
Do not patch or specialize the shipped code for legacy CPUs.

**Evidence.** Intel SDM 253666-093US, BSF and BSR, footnote 1 (September
2026), specifies preservation on zero, allowing a 32-bit operation to
clear just the upper half on some older processors. SDM 253667-093US,
TZCNT, specifies the width result on zero and the legacy BSF decoding
when BMI1 is absent. The four-byte compare uses a F3-prefixed 32-bit scan
with destination preloaded to 32. The five-byte case of an equal head
and a different tail cannot return equality under I17. Allowing an
arbitrary legacy result admits that error; it is not a hardware finding.
Diagnostic replay 52876025839 returned -1 with the original code and 0
for a replacement modeling zero on zero, across all four profiles.

**Inventory.** GNU objdump's executable disassembly of the default x86-64
archive in diagnostic 52877674063 printed 40 BSF, 48 BSR and 50 TZCNT
instructions, no LZCNT. The last count includes the legacy BSF encodings.
A loose nearby-preload heuristic found `memcmp`; it did not establish
which other sources can be zero, and is not a precondition audit.

**Use and limits.** Run `bash tools/lab/run.sh x86_64 asm` after pushing a
candidate. The wrapper checks all twelve artifacts; it solves the two
unique bodies once each. Both local fixture models together took about
one second with exploratory Z3 5.5.0, not the whole wrapper. The checked
range is `memcmp`, not every decoded scan or the feature detector.
Revisit if the compiler changes a lowering or if another zero-source
site is found. Use an independent ISA decoder if the opcode subset grows.
