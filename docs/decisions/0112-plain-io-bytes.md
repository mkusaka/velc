# 0112: Check the non-cancelling I/O bridges at the kernel boundary

**2026-12-31 · Adopted**

**Decision.** Check the complete `__velc_read_plain`, `__velc_write_plain`
and `__velc_close_plain` instruction spans in the split archive and
interpreter. A small decoder checks the syscall setup, result branches, TLS
store and return frame. The pinned CI Z3 checks result and errno handling
against the portable rules for every Linux return word. No new tool or
runtime input is added.

**Trial.** Native run 52925894531 provided the initial x86-64 and AArch64
bytes. Local ELF/archive fixtures rejected number, error cutoff, TLS and
EINTR mutants in the model and hash checks; a moved branch and a duplicate
index entry were independently rejected.

**Limits.** These internal bridges do not use the public cancellation
wrapper. This check does not model the kernel, a caller's buffer validity
or the routines that initialize the current thread record. It does not
claim that all internal syscall sites emit these bodies.
