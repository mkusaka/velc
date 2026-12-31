# 0109: Check the process exit and stack-check bytes at the kernel boundary

**2026-12-31 · Adopted**

**Decision.** Decode and pin `_Exit` and `__stack_chk_fail` in the split
archive and native interpreter. Compare the exit syscall numbers, sign
extension and loop edge with the runtime's verified request contract and
musl's fallback. Check the first crash operation and the fallthrough trap,
not Linux signal delivery. Bind the weak hidden archive alias to its
indexed crash entry by member, section, value and size, and require the
interpreter alias to remain private and absent from its dynamic symbol
table, using a symbol extent corroborated by mapped SysV and GNU hash
metadata instead of the section size alone. Reuse the pinned CI Z3 and
ELF binding checks.

**Trial.** Native work run 52923227011 supplied the instruction bytes.
Local ELF/archive fixtures reproduced the symbol spans and rejected wrong
syscall numbers, raw status operands, back edge and crash instruction.
The MOV-RDI and UXTW controls change only the raw request's upper bits.
The Arm edge mutant skips the X0 restore and can pass the previous
syscall's return value. Alias controls change only metadata, not code.
No new tool is packaged or installed.

**Limits.** The distinct `_exit` thunk that calls `_Exit` remains outside
this check. Successful `exit_group` terminates the group, and successful
raw `exit` terminates only the caller (and the process if it was the last
thread). If both keep returning to the next instruction, only retry and
nonreturn to the caller are established. User-mode `hlt` raises #GP; on
Arm the page-zero store may fault, or it may succeed and then reach BRK.
None of those exceptions proves delivery, fatal default disposition or
process death if a handler or tracer intervenes. Revisit the pins if the
emitted instruction forms change.
