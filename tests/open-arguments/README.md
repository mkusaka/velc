# Native open argument plan

The x86-64 entry still handles the C variadic condition and tail-jumps to
the Rust wrapper. The verified Rust argument plan chooses Linux syscall
2 or 257, carries the supplied path word and directory descriptor,
adds `O_LARGEFILE`, and converts the mode word for the selected argument
positions. The actual wrappers consume that plan; their kernel return to
errno mapping is unchanged. This is not a proof of C varargs handling,
path validity, kernel effects, cancellation or the post-success CLOEXEC
handling in open.

`check.sh CORE` builds one SDK C object for native and pinned musl static
executables and one PIE run under both interpreters. Its forked fixture
installs an in-process filter that refuses all open/openat calls. Twelve
cases distinguish expected arguments (EAGAIN) from mismatches (EPROTO):
with or without an optional mode, O_DIRECTORY, the incomplete O_TMPFILE
mask, actual O_TMPFILE, and O_CREAT|O_CLOEXEC. The fixture checks syscall
number and low input words and intentionally does not dereference a
linked path. `negative.sh` changes the executed openat mode word to zero
and requires a Verus postcondition failure before object emission.

For the frozen compiler and current release flags, the ordinary and
verified runtime objects are byte-identical to the pre-proof runtime
object (the expected reference digest is recorded in the focused run).
