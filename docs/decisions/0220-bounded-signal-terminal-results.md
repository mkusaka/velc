# 0220: Check native signal-set and descriptor results

**2027-01-02 · Adopted**

The signal-set entries execute in both native builds. Musl 1.2.6 uses a
single 64-bit word of `sigset_t` on these targets, with `_NSIG == 65`.
The oracle checks the result, errno, low word and arbitrary frame word.
A shared aligned arena represents exact aliases, overlapping tails and
disjoint sets. Disjoint placements can be compacted without changing any
word used by musl. Also supply unwritten storage to operations that only
write it, and an arbitrary pointer on branches that do not access it.

Private signals 32 through 34 are excluded from fill and mutation but not
membership. The controls include filling those bits, denying their
membership, and clobbering a tail word. The only stub is the per-thread
errno slot. These calls do not touch the kernel or any library atomic.

Terminal checks cover the descriptor, native ioctl number and operation,
input C ints or writable output objects, returned value and errno. `tcdrain`
must take the cancellation route with operand one. The two PID queries stay
limited to zero-or-error ioctl status with an arbitrary PID output; the
other terminal checks accept every modeled reply. Window state, descriptor
lifetime and actual cancellation are outside the check.

`clock_getres` forwards both native arguments. `sync` ignores its reply
without setting errno. `wait3` forwards all operands to `wait4`, whose
native routing is checked separately. The eventfd entries must call the
same interposable I/O entry as musl and pass exactly eight bytes, including
the write value or read address. They preserve the delegate's errno.
No new executing trust or atomic sites; all changes are verification-only.
