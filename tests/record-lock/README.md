# Native record-lock and close compatibility: Linux x86-64
Run bash tests/record-lock/check.sh target/velc with the pinned musl prefix.
The one pinned-musl C object drives native/reference static and owned PIE
executables, with strict C11/C++17 SDK declarations and ELF metadata checks.
Each arm exclusively creates its own file in a private directory, opens a
second independent file description, then unlinks it before the lock tests.
Only one fixture-owned child is forked; pipes and alarms bound the handoff.
A fixed 25ms poll verifies no early F_LOCK completion, then the child succeeds
once its parent releases the owned range. No foreign processes or files are
inspected or signaled. The fixture includes lower/upper range boundaries, a
negative length, failing negative start, zero length to future EOF, own lock
inspection, a competing writer/read-lock distinction, errno preservation,
unknown operation, invalid FD, and ignored posix_close flags.

The Verus request code preserves the entire signed input, picks exact fcntl
operation/type, passes SEEK_CUR and initializes native flock state including
reserved padding. Predicate helpers characterize F_TEST success. Physical
locking, blocking, kernel error status, C descriptor lifetimes and raw C
layout are trusted/tested, not mechanized. The runtime does not implement
pthread cancellation of a blocked F_LOCK. posix_close is intentionally just
native close, matching pinned musl even for unknown flags. No nonexistent
dynamic lockf64 alias is exported; only its feature-gated source macro exists.

Run bash tests/record-lock/proof-negative.sh to reject two real source
mutations before object generation (F_TEST type and signed length).
