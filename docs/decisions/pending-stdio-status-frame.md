# Pending: Check the native FILE status entries and their frames

**2027-01-02 · Trial**

Check the actual `feof`, `ferror`, `clearerr`, and `fileno` routes. A native Kani harness uses all seven live backend tags and the full FILE metadata and cursor image. It covers serialized raw calls and the public elided, initially free, and recursively owned lock routes with a modeled current thread ID. It observes the real errno lookup as well as the value, so a redundant write of the expected value cannot stand in for preservation. No backend transfer is invoked, and no other thread participates. Contended admission, lifetime, and termination stay outside this claim.

The public declarations have one unrestricted `FILE *`; the `_IO_` aliases have that same ABI and no separate header declaration. There is no pair of pointer parameters to separate. An alias spelled `unlocked` here still names the locking entry. Check that identity in the native archive and owned DSO, and refuse a dynamic alias whose type and binding are unchanged but whose target is wrong. The native frame fixture exercises the real recursive lock after starting a thread, distinct EOF and error states, a preserved read window, and the descriptor and EBADF paths against pinned musl.

The first bounded runs stayed in verification for over half an hour. Replace only the excluded contended slow path with a failing boundary: reaching it fails the check, rather than assuming it away. The free acquisition, recursive ownership, lock release, and status bodies still execute normally.

No product code is to change: the test mount and re-exports exist only under `cfg(kani)`. Require native checks, byte-identical objects on both CPUs, and refusals in the named result, flag frame, errno-access, errno-value and lock-entry assertions. The errno-access mutant writes the value already stored, so the value assertion alone cannot refuse it. A result after contended admission is not established by these harnesses, and no serialized-only precondition is imposed on a public entry.
