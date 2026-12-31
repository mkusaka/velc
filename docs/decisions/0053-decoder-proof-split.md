# 0053: Compose proofs at the packed decoder state

**2026-12-31 · Adopted**

The UTF-8 leaf proof does not check the incremental decoder or its reads.
An independently specified check of `decode` needs the fact that an incomplete
character is represented by a state word with the high bit set. This is the
marker used by musl 1.2.6 `src/multibyte/mbrtowc.c`; it is not a claim that
velc's other packed bits match musl's representation.

**Decision:** prove `pack`'s pending marker and numeric lower bound in Lean over
Aeneas's translation of the original Rust. Prove the decoder bounds and status
contracts in Prusti. Run the tools in that order in an extended job, and stop
before Prusti if the independent marker theorem or a control fails.

Prusti alone left the bitwise OR marker obligation unresolved after 548 s
(run [52853523299](https://github.com/mkusaka/velc/actions/runs/52853523299)) and
again with intermediate facts. Lean reduces it by cases on the marker tags
and the bitwise OR rule. The staged code's executable definitions are compared
with the shipped source in each half, and both halves use the same source file.
`packed_value` proves exactly the one `pack` postcondition imported by Prusti.
The axiom audit accepts only standard Lean foundations.

Prusti checks every modeled readable prefix and decoder state: each read is
inside the prefix clipped to the byte budget, any complete return reports at
most four bytes in that prefix, and the incomplete and error statuses obey the
specified state rules. It also checks the exact initial NUL, ASCII and C-locale
single-byte results. The status contract follows C11 §7.29.6.3.2, POSIX
`mbrtowc`, and musl's reset behavior. There is no test-length cutoff. The safe
prefix models the caller's initialized memory; no raw C pointer, physical errno
write, multibyte payload, whole UTF-8 acceptance, or termination theorem is
claimed here.

On a four-core runner the composed trial (commit `a5632a7a`, Actions
[52859785436](https://github.com/mkusaka/velc/actions/runs/52859785436)) took
265.711 s. Lean refused a false marker spec and a body that clears the marker.
Prusti refused an incorrect empty-input payload, maximum length of two, and
read at the byte budget, at the stated contract locations. The source
comparison refused a changed loop step.

Keep the existing routine leaf job small. Run the decoder explicitly until
cold costs are stable. Revisit the split if Prusti can check the marker within
the same budget or if keeping the exact Lean toolchain becomes impractical.
