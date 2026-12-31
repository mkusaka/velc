# 0107: Check x86-64 memmove over the same bytes as memcpy

**2026-12-31 · Adopted**

**Decision.** Bind `memmove` independently in every split archive and
both DSOs. Require the same canonical body as `memcpy`, so the disjoint
proof applies without a duplicate solver run. Add separate entry and
loop queries for overlap, using the same decoder with the additional
backward loops, branch setup and vector encodings. The reference is the
single initial memory image, as in the AArch64 model.

**Trial.** The four profiles in work run 52916850905 have the same
canonical `memcpy`/`memmove` bodies. The 128-byte step's boundary separates
loads of the final tail from earlier stores within that step. Using this
boundary instead of pairwise load/store comparisons in directional loops
avoided a timeout observed on the AVX2 fixture. The local Z3 trial then
returned UNSAT on all three shapes and SAT on all four controls per shape,
in about 2.2, 7.0 and 4.5 seconds including controls. CI runs independent
copy and move models with at most three solver workers on four cores.

**Limits.** Both directional overlap proofs use arbitrary lengths and byte
values subject to valid non-wrapping ranges and the SysV ABI. The CPU/cache
binding and detector ABI are premises, not a proof of feature detection.
The controls for early writes test actual aliasing of later reads, with
concrete overlap gaps; those gaps do not bound the positive queries.
Revisit the decoder and provider binding if the emitted functions change.
