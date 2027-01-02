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
