# S92 reconstruction: Linux control ABI

Source-only candidate. The three public entries perform native x86-64
syscalls; none is a stub. `prctl` uses a SysV register bridge with four
unsigned-long argument words. `arch_prctl` intentionally has no SDK
prototype; its fixed-musl equivalent is an ELF-only export. The two other
names require their normal SDK declarations.

The actual entry points consume their checked word plans; the existing
`checks::error` contract applies to raw Linux return-word decoding. System-call
instruction/effects, SysV register transport, pointed-to storage, actual errno
store, and concurrent callers are outside those proofs. This fixture checks
GET-only FS/GS and exact query-only personality (no state/address recorded);
PR_SET_NAME affects only a disposable fork child. Permission denial is failure,
not skipped success. Tests do not implement or invoke privilege controls.

No Verus, native fixture, original S92 reproduction, or pinned compatibility
claim accompanies this unconfigured source preview.
