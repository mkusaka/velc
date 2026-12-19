# Native BSD diagnostics and GNU program invocation names

The diagnostic family uses the existing native SysV variadic adapter and
formatter, with stderr locked for the entire message. This keeps candidate
messages contiguous against other ordinary stderr operations; musl does
not promise this same lock granularity. In errno-reporting calls the errno
sample happens after the format attempt, like the pinned musl. Fatal calls
release the stream lock before ordinary exit, preserving callbacks and
buffer flushing. Byte diagnostics preserve a previously chosen wide stream
orientation. C programs must synchronize mutation of program-name globals.

The strong short/full program name objects and their two weak GNU aliases
are initialized from argv[0], or the kernel AT_EXECFN tag when argv[0] is
null (with an empty string for missing metadata). A normal empty argv[0]
stays empty. A dependency constructor sees them before main and can mutate
them without those mutations being erased on re-entry to CRT setup.

Verus checks the actual last-separator scan and segment state transition.
Initial mapped strings, FFI and physical output, SysV varargs, loader alias
bindings and exit hooks remain trusted or have native differential gates.

The empty-name case uses a host-only POSIX execve launcher because some
Python spawn implementations reject a deliberately empty argv[0] before
the fixture runs. All four fixtures must observe exactly two empty names;
an otherwise successful reference launch with a nonempty substitution
must fail that witness.
