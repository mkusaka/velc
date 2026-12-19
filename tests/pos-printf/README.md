# Native positional narrow printf
The pinned musl limit is nine argument positions. Numbered conversions,
numbered width and precision, repeated equivalent typed references, ordinary
literal dollars and %% are supported. Signed/unsigned lengths, strings,
pointers, binary64 and true binary80 reuse existing formatting. %n has native
width-specific output sinks (also on the ordinary sequential path); GNU %m
works within a positional format as an unnumbered, no-argument directive.
For the two frozen C locales, the grouping flag is accepted without inserting
separators; string precisions count bytes like the pinned narrow formatter.

First validate the whole positional table without reading va_list or altering
any buffer except the mandated final NUL on error. Then walk used positions in
ascending order and consume each once from the correct SysV lane; rendering
uses immutable cached values. Existing allocated wrappers may run two
separate render calls against independent va_list copies. A width/precision
overflow during rendering can preserve already-emitted prefix bytes, and
a preflight gap/error leaves no partial positional conversion or count store.
Valid writable pointers of the required C type for %n and complete matching
varargs are caller preconditions; varargs themselves are untyped at runtime.
Numbered wide-string/character modifiers, GNU positions >9, custom locales,
and whole-ABI/end-to-end printf claims are outside this increment. Undefined
mixed positional/sequential argument consumption, position zero, type
conflicts and gaps are rejected rather than reading uninitialized storage.
Do not compare the undefined controls against musl or libc functions that
accept them accidentally. The POSIX h/hh and default-width forms are treated
as distinct position interpretations to avoid the reference's last-type reuse.

Verified live rules include 1–9 recognition, type classification, register/
overflow lane assignment, unchanged unrelated table slots, repeated-type
admission, exact contiguous prefix, count-store length admission and output
width admission. Physical C format/argument/storage provenance, raw pointer
writes and end-to-end formatting remain explicit trust boundaries. Portable
replay uses the same C object, pinned musl, native static and native PIE with
the owned sole interpreter/dependency, exact errno and rounding flags, guard
pages for formats and targets, separate undefined controls and untouched
upstream functional snprintf plus four regression drivers.
