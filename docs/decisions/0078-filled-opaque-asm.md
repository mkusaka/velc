# 0078: Record the opaque buffer premise

**2026-12-31 · Open**

`caller::filled` is shared by the resolver, mount-entry parser, gettext
catalogues and random-state code. I30 records an open premise, separate
from I1's writable loan: every byte must already be initialized before
constructing `&mut [u8]`, and the allocation must remain live and
exclusive for the whole loan. The compiler treats the inline assembly as
opaque, but its only line is a comment. It writes and initializes nothing.

A resolver caller may give an uninitialized answer (`query.rs:255`), and
the gettext catalogue allocates uninitialized storage (`gettext.rs:302`).
Neither caller establishes I30; this is not an extra C/POSIX caller duty.
Miri refused the inline assembly itself. The extracted one-byte fixture
with the same no-write runtime effect failed recursive validation before
any read. On the resolver path, musl 1.2.6 passes writable memory to
`recvmsg` and tests the returned length before reading the response.
No native output difference was observed. This record changes neither
shipped code nor the proof pins.

Replay the documentation check with `git diff --check` and `python3
verification/boundary.py --changes`; the five annotation rows keep their
keys, digests and verdict classes. There is no new CI job or Kani claim.
