# S92 reconstruction: private retirement leaf

The static entry shares the unchanged last instructions of detached-thread
retirement. It accepts the original SysV C pointer/length arguments directly;
it does not run the other entry's clear-tid and auxiliary mapping setup. The
caller remains responsible for prior retirement work, legal owned mapping,
blocked ordinary user signals, and ensuring its stack is expendable.
No stack read/write, call, or return appears after the new entry label.
Both syscalls are native. Failure of the unmap syscall is not communicated,
because the leaf always attempts task exit. Assemble/link effects, privileges,
kernel, memory ownership, and progress are outside Verus.

`check.sh CORE [UNCHANGED-S91-THREAD-OBJECT]` is a non-executing ELF/byte gate.
The retirement section has a locked digest from the rebuilt S91 reference;
supplying its thread object additionally compares every byte directly.
It checks the real original archive and interpreter before reporting any ABI
matching result. The draft itself does not qualify either original S92 lane.
For later validation only: run separate bounded children linked to each
archive; each allocates a private disposable stack and uses a tiny noreturn
SysV bridge to jump directly to the leaf on that stack. The parent may wait
only on the child it created, require exact exit status 0 and timeout
refusal, and never dereference that child's mapping. Such a fixture would
observe process status and completion, not kernel unmap success absent a
separate independently justified observation. Do not call the leaf on
the harness's live stack or use an application/shared mapping.
