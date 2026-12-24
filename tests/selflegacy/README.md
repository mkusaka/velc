The pinned musl setpgrp() calls setpgid(0,0). brk() and nonzero sbrk()
return ENOMEM without moving the break; sbrk(0) queries it directly.
The same C object is linked with both static providers and run as one PIE
with both interpreters. A mandatory syscall argument filter in the disposable
child forbids nonzero brk and nonself setpgid arguments; the parent does not
change process group. No process identifiers are recorded.
