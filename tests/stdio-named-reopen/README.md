# Named reopen of a stream with unread input

freopen with a name discards the unread input, tries to move the old
descriptor back by its length and then replaces the descriptor. Like in
musl, a rewind that fails does not matter, whatever the error is: a pipe
gives ESPIPE, and the controls inject EIO. Callback and memory streams have
no descriptor to replace, so the call fails and closes them. The proof does
not cover kernel or callback results, ownership of the stream or raw I/O.

The main fixture owns each pipe and replacement file. It checks two unread
bytes and a separate pushback case, the return value, the retained errno,
the descriptor and inode after reopening, the reset read-ahead and
orientation, and the exact replacement content. The same C object runs
static, and the same PIE runs under both interpreters.

    bash tests/stdio-named-reopen/check.sh COMPILED_TARGET
    bash tests/stdio-named-reopen/controls.sh COMPILED_TARGET
    bash tests/stdio-named-reopen/negative.sh

tests/freopen covers calls without a name and output failures.
