# Pending: Bind forward and reverse byte searches to their actual loads

**2027-01-02 · Trial**

`memchr` needs bytes only through the first match or the bound. `memrchr`
needs the full span; neither needs a byte at zero length. The C entries
borrow the modeled storage and the result retains the source provenance.
The result concerns the observed representation under I15, not a stronger
initialization rule for C padding.

Use one witness type for either the existing span permission or the string
byte permissions. SSE2 forward memory search and string search use the same
V6 leaf, not two interpretations. AArch64 uses V9 for equality against an
arbitrary key: a full window may be unaligned, and a partial window needs
alignment and one readable byte under I16. This also supplies AArch64
`strrchr` and `rindex` with the exact backward-window result. O8 isolates
wrapping address movement; O9 stays limited to the one-byte machine probe.

The native assembly templates are shared with the model fixtures. The
bounded checker now replaces the shared template, not an uncalled facade.
Its wrong byte, wrong key, wrong result and clobber controls remain
separate. On the integration base, a string witness also carries the ghost
index of its first cell so the common SSE2 mask still accepts two starts in
one shared owner. Native cases include zero-length null memory searches and
an early match with a `SIZE_MAX` bound; reverse search has no oversized-range
claim. The step 127 integration first omitted the visibility of the shared
specification body; expose it to the other string scanner without changing
any runtime code. The x86 full verifier build also encountered an inherited
Clippy refusal in the unrelated makeshim unit. Verify core, stdio, and
wintparse separately rather than changing that unit. The first pre-merge
x86 run verified the core but refused the unassigned shared file. The first Arm run also required explicit quantifier proofs
mapping the zero mask back to the indices of the borrowed window. ELF identity is required for `memrchr` in the archive, owned DSO,
and hosted x86-64 DSO. Do not promote the entries until the exact native
runs pass, including whole-object comparisons with the validated base.

The legacy `key_mask` wrapper of 0214 has no caller left and is removed.
