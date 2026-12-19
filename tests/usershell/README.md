# Native shell-name iterator, synthetic test only

The pinned musl 1.2.6 legacy iterator first uses a read-only stream
opened in close-on-exec mode; it falls back to the two builtin text labels
/bin/sh and /bin/csh if that open fails. This does not run or inspect
either shell. setusershell() keeps a live stream and does not rewind it;
endusershell() closes only the stream and retains the owned getline
allocation. The caller must serialize these process-global operations.

The harness wraps fopen, fmemopen, getline and fclose at link time.
Every intercepted fopen is contract-checked, and the only path passed
to the real fopen is an exclusively created fixture in a private
temporary directory. A rejected fopen uses an exact read-only fmemopen
over the builtin labels. No test reads the host's shell configuration.
The wrapped same C object runs on pinned musl ET_EXEC, native velc
ET_EXEC, and velc's static PIE. The owned DSO is checked for ELF metadata
only, since a DSO with locally bound fopen cannot be isolated by the
executable's static wrap. No ambient dynamic run is attempted.

The input controls cover byte-zero comments/blank lines, leading spaces,
CR retention before a trailing LF, a leading NUL, actual 2 KiB getline
growth, missing final LF, persistent EOF, close/reopen retaining the
allocation, and failure of both the open and the fallback. C and C++
declarations are present in GNU/BSD modes and absent under strict
POSIX/XOPEN profiles. No portability claim applies to concurrent callers
or access to host account databases.
