# Named FILE reopen after an unseekable input rewind

With unread bytes on an ordinary fd-backed pipe, named replacement
discards the old input window on ESPIPE, then continues through the
existing open and descriptor replacement code. The contract narrows
the ignored failure to ESPIPE and preserves the old NULL-name rule,
which already ignored ESPIPE regardless of backend. Named memory
or callback streams and other input errors do not get this allowance.
Output-drain failure policy is unchanged. This proof does not verify
kernel or callback results, FILE ownership, or effects of raw I/O.

The main fixture owns each pipe and replacement file. It checks the
previous two unread bytes and a separate pushback case, actual return,
retained errno, reopened FD and inode identity, reset read-ahead and
orientation, and exact replacement content. The prior implementation
returned NULL and closed the prior FD, with identical ESPIPE in errno;
the fixture never dereferences a FILE after the failed call. Comparison
is same C object static and the same ordinary PIE under both native
interpreters.

    bash tests/stdio-named-reopen/check.sh COMPILED_TARGET
    bash tests/stdio-named-reopen/controls.sh COMPILED_TARGET [PRIOR_TARGET]
    bash tests/stdio-named-reopen/negative.sh

Controls keep ordinary seek success, fail closed on a synthetic EIO
for only the fixture's owned fd, and retain named callback and memory
failure. Existing tests/freopen covers NULL-name and output failures.
The negative gate requires the exact postcondition rejection and no
object for wider admission of EIO or of a named non-fd stream.
