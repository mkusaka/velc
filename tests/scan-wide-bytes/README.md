# Native wide destinations in narrow scanf
This increment extends narrow sscanf/vsscanf, fscanf/vfscanf and stdin
scanf/vscanf with %lc, %ls, %l[bytes] and pinned %C/%S aliases. The input
remains a byte string or byte-oriented FILE; it does not implement the
wide-input fwscanf family. Built-in C/POSIX and C.UTF-8 use the same native
mbrtowc/mbsinit implementation as other interfaces.

Width is a byte budget **as in pinned musl 1.2.6**, including default
width one for %lc, even when a multibyte scalar needs more. A scanset
clears or admits bytes before decoding, not abstract wide characters.
Only a complete scalar is stored, including a FILE input NUL where
permitted. Matching strings/scansets append one wide zero; %lc never
adds a terminator. A partial codepoint at end or width limit is an input
failure without synthetic errno; an illegal byte sequence comes from
the native codec with EILSEQ. On a normal terminator, lookahead is restored;
a byte rejected after a partial codepoint is consumed before reporting
input failure, as in the pinned stream. %n reports input **bytes**.
Suppression still decodes, but does not write or count an assignment.

The source-backed verifiable rules cover alias/type admission, byte-width
and wchar cursor counts, decoding status classification, partial/rejected
byte disposition, success/mismatch/input failure and terminator writes.
Actual locale state and native codec contract, FILE lookahead/pushback
implementation, correctly typed aligned writable destinations and raw
storage are explicit trust boundaries. No positional scanf, %m allocating
extensions, other locales, architectures, or end-to-end libc equivalence
is claimed. The matrix uses guard pages for the C format, input and wchar
destination, real fmemopen plus nonseekable pipes, actual stdin APIs and
9,000 input bytes on guard-isolated 16 KiB pthread stacks.
