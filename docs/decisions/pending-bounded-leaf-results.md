# Check legacy stat, semaphore and byte-conversion results at their entries

Use native bounded execution of the shipped entries on Linux x86-64 and
AArch64. The independent reference is musl 1.2.6: `src/stat/__xstat.c`,
`src/ipc/ftok.c`, `src/thread/sem_{init,destroy,getvalue}.c`, and
`src/multibyte/{btowc,wctob,internal.h}`.

The legacy stat wrappers pass through the modeled C delegate. Check the
version-independent route, descriptor, pathname address, flags, result,
errno at the boundary and on return, and an arbitrary output/frame byte.
`ftok` forwards the pathname and joins the low inode, device and project
bits. Its delegate supplies a valid stat result or fails without writing.
Neither harness proves how the stat delegates produce their result.

The semaphore checks cover the three initialization words and untouched
surroundings, successful no-op destruction, and the decoded count for any
observed word. The caller supplies properly aligned exclusive storage for
init and live storage for the queries. The count check adds no claim about
interleavings, memory ordering, or semaphore wait progress.

Byte conversion checks all int and wint_t inputs in both native locale
modes. The locale lookup supplies the width; locale installation and ABI
are outside the proof. Each changed route, stored value or result must
fail at its named source assertion. Do not count a compile error or an
unwind failure as a refusal.

The next adapters use musl `src/stat/lchmod.c`, `src/mq/mq_unlink.c`,
`src/ipc/semget.c`, `src/misc/getpriority.c`, `src/termios/tcgetsid.c`,
`src/unistd/tcgetpgrp.c`, `src/mman/posix_madvise.c`, `src/linux/mlock2.c`
and `src/fcntl/posix_fadvise.c`. The lchmod delegate checks no-follow,
flags, descriptor and path identity; it makes no claim about chmod effects.
For mq_unlink, the first byte decides the name operand and EPERM becomes
EACCES. The advisory status calls have only zero and negative errno replies;
these statuses are the Linux boundary, not a claim about resource effects.

The earlier semget test used the shared short-transcript model. Require
exactly one full-register request or none when the count is too large.
The earlier priority and terminal PID checks also restricted successful
answers. The new tests include every nonnegative int and every Linux error.
Only success allows the PID ioctl to write its private result word.
Keep the narrower status and reply claims for unrelated entries unchanged.

The timer checks use `src/time/timer_{gettime,settime,getoverrun,delete}.c`.
For live native IDs or owner-tagged handles, check the ID conversion,
flags, pointers, raw versus errno-translated result, and the deletion mark
before the owner wake. Do not claim arbitrary forged handles, owner
lifetime, concurrent ordering, or timer creation and service behavior.

For `mbsinit`, `localeconv` and the locale width query, use the musl
multibyte, locale and ctype statements. Check null and any state image,
all localeconv fields, and global-vs-thread character-type selection,
including untouched startup C state. Model the installed thread-record
instruction and the native selector slot; this does not prove publication,
locale ownership, or any other category.
