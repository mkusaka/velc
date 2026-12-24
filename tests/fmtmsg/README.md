# Native fmtmsg (pinned musl v1.2.6)

Reference source: public-domain Isaac Dunham implementation at
src/misc/fmtmsg.c, SHA-256 27354c57b1827561585a73dbe9f2d7f97cd73563d4043cf2907912c8faaebb6e.
The Unix classification bits select the native outputs, not a logging daemon.
Console is always unfiltered; stderr uses MSGVERB with the pinned exact
literal colon-token grammar. Empty or unrecognized fields fall back to all
fields, except a single trailing colon after a valid token. Unknown nonzero
severity preserves the observed musl string "(null)". The implementation
uses actual native dprintf and the reviewed hidden current-thread
cancellation-mode metadata to disable/restore the state on every path.
This is not public cancellation delivery or cancellation-point support.

From the repository root with pinned references and the hidden metadata
module already integrated:

    python3 tests/fmtmsg/gate.py --core target/velc --musl "$MUSL_PREFIX" --libc-test "$VELC_REFS/libc-test"
    python3 verification/mutants.py stdio

The unchanged pinned upstream libc-test API file compiles against both SDKs.
One C object per static/PIE family is shared between providers. Only the
static fixture requests console output: its link adapter accepts exactly
the literal console path and redirects it to an already owned descriptor or
injects an absent-console result. No real console is opened by any arm.
stderr is redirected to a private pipe, closed for Linux EBADF, or directed
to Linux's dedicated synthetic ENOSPC device (/dev/full); its device identity
is checked. The owned PIE fixture explicitly rejects console flags. Raw
fragments, output bytes, return/error values and the masked metadata
restoration are checked; the native proof controls falsify the exact stored
token, classification route and both-errors status transition before object
emission.

C pointers/env lifetime, actual varargs argument ABI and descriptor writes
remain native-test boundaries, not machine proofs of operating system behavior.
