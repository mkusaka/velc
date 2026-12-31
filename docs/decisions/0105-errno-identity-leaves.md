# 0105: Check the emitted errno and identity syscall leaves

**2026-12-31 · Adopted**

**Decision.** Check the complete exported functions in each shipped archive
and native interpreter. Match the TLS operation and effective errno offset
against the layout contract. Match each syscall number against the Linux ABI
and check the operand registers initialized by the emitted wrappers. Reuse
the small decoder/SMT approach rather than add an ISA model to CI for these
linear functions. Each function's raw bytes have their own SHA-256 pin.

**Trial.** Native disassembly in work run 52915757586 provided the exact
bytes in both interpreters. Repackaging those bytes as local ELF/archives
exercised the binding checks, correct and wrong queries and failed hashes,
in about 0.12 s per CPU with exploratory Z3 5.5.0. The actual gate instead
uses the pinned CI solver and artifacts from the normal build.

**Limits.** This checks address arithmetic, not TLS installation or the
erased errno right, and not the kernel's implementation of the syscalls.
Other inlined copies and syscall call sites need their own code binding.
Revisit the pins and the model if the record placement or code changes.
