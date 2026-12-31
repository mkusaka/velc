# Check the process exit and stack-check bytes at the kernel boundary

**Decision.** Decode and pin `_Exit` and `__stack_chk_fail` in the split
archive and native interpreter. Compare the exit syscall numbers, sign
extension and loop edge with the runtime's verified request contract and
musl's fallback. Check the first crash operation and the fallthrough trap,
not Linux signal delivery. Reuse the pinned CI Z3 and ELF binding checks.

**Trial.** Native work run 52923227011 supplied the instruction bytes.
Local ELF/archive fixtures reproduced the symbol spans and rejected wrong
syscall numbers, status operands, back edge and crash instruction. The
kernel-return assumption is deliberately weaker than successful termination:
if the kernel keeps returning, the decoded loop repeats the same request.
No new tool is packaged or installed.

**Limits.** The distinct `_exit` thunk that calls `_Exit` remains outside
this check. `hlt` privilege and page-zero fault behavior are hardware and
mapping premises. If the Arm store succeeds, the following BRK is still
checked. Revisit the pins if the emitted instruction forms change.
