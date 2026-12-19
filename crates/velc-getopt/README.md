# velc static getopt

Independent Rust no_std implementation for the Linux x86-64 static
runtime. Public getopt, getopt_long, and getopt_long_only, option-state
data, and musl weak aliases optreset and __posix_getopt. Calls velc
write and uses velc strlen if emitted by the compiler. It does not
require hosted stdio, heap, locale, or shared-loader TLS.

Run make static-tests to build both static programs from the same C object,
compare all binary records and stderr, and verify ownership and output.
The 13,000 generated cases cover options, long exact versus abbreviated
matches, optional/required operand positions, reset, --, operands,
permutation, missing/unknown diagnostics, selectors, flags, and the
final argv vector. Tested ASCII input. The implementation decodes UTF-8
short option scalars with bounded NUL-aware reads, but locale selection,
encoding-specific errno, translated diagnostics, and stdio locking
equivalence are outside scope.

Verus observes the actual emitted classification/state helpers, long
option token width and associated prefix/exact matcher, including
bounds and maximality. The token proof follows through the constructor
into the selected match implementation. The pointer-to-view binding
and raw one-byte load are trusted for those proofs. The global-state
orchestration, raw C-array mutations, stability of C pointers,
UTF-8 decoder, and end-to-end permutation/diagnostic effects are
tested, not fully proved. This API has process-global mutable C state;
callers must serialize accesses and provide valid argv/options arrays.
