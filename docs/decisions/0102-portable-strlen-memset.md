# 0102: Reuse the emitted strlen and memset checks instead of a second decoder

**2026-12-31 · Adopted**

Alive2 checks the LLVM-only ctype functions. Its opaque inline assembly does
not test the library's memory/string instructions. The integration line now
checks emitted `strlen` and `memset` on both CPUs against common portable
contracts: first NUL and byte fill. These are representative entries, not a
claim for every memory/string routine or CPU dispatch in the library.

Runs 52871288440 and 52871283638 checked x86-64 and AArch64 artifacts. Both
strlen checks refused wrong prefix, loop or terminal behavior; both memset
checks refused wrong stores and loop strides and checked the bulk path. A
changed byte hash and an invalid public entry were refused when applicable.
Memset took 14.85/14.90 seconds excluding setup; AArch64 strlen took 3.37
seconds, and the x86-64 checks took about 0.31 seconds per profile.

Independently disassembled the x86-64 memset from each of the four profiles
in run 52872352893. The same 431 bytes appeared in all four and matched the
adopted hash. A scratch checker exercised all short sizes 0..2047 with
symbolic addresses and fill values, and summarized the larger REP branch
under DF clear. It rejected moving a first-window store at size 129 and
changing the REP byte store to a wider store. The local check and controls
took 2.980 seconds. That is a bounded short-path evaluation and an abstract
bulk check, not a replacement for the existing entry and loop SMT models.

Run 52879313734 also compared seven AArch64 memory/string suites to pinned
musl: hashes and guard-page outcomes matched across 35,330,636 calls in
6.177 s on four workers. The x86-64 run passed 67,602 exact memcmp cases
per candidate host plus copy, overlap, fill and guard-page tests in 1.752 s.
Separate x86-64 controls rejected a one-byte overread, symbol-owner fallback
and a sign-only memcmp in 3.916 s. These native comparisons sample behavior;
they do not prove equality of the CPU and portable implementations.

Do not add the scratch decoder. The existing checks cover the full input
ranges under their declared premises and have actual artifact controls. Keep
I14/I16 for strings, ordinary writable memory, and the documented ABI and
DC ZVA premises for fills. Revisit a separate instruction semantics only
when it can reduce trust in the hand-written decoder or cover a new leaf
such as a dispatched memory comparison or copy with a full memory frame.

Keep `verification/asm/copy_bulk.py` as an on-demand cross-check of the
hand-lifted disjoint bulk-copy leaves against one portable byte snapshot.
The SMT checks are an entry/prefix step and final-tail frame for the
AArch64 64-byte loop (n >= 129) and one REP MOVSB byte step (DF clear) for
x86-64. They assume non-wrapping, disjoint valid ranges and ordinary
memory. DSO checks bind only the inspected blocks of `memcpy` and
`memmove`, not dispatch to those blocks, overlap, or the instruction model.
Run 52882330041 found both blocks on each CPU and refused byte mutations.
Pinned Z3 rejected a moved ARM tail at n=129 and a wide x86 final store at
n=2048, as expected. The combined ARM check took 0.391 s; the artifact-only
x86 check 0.126 s. The integration line now has broader per-CPU copy
checks; do not add this overlapping subcheck to push CI.
