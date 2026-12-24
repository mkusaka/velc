# C/POSIX regex, opaque high bytes
Pinned musl 1.2.6 maps C/POSIX non-ASCII bytes to U+DF80..DFFF opaque
code units, not UTF-8 or printable Latin-1. Their ordering and equality
are exactly the unsigned-byte ordering implemented here. ASCII character
classes and case folding remain ASCII in C/POSIX; negated classes can
match opaque units. UTF-8 locale compilation/execution keeps the existing
decoder, boundary handling, and invalid-input policy. Regex program,
recursion, work, and submatch limits are unchanged; this is not a proof
of the whole matcher or locale/POSIX parity.

`check.sh [target/velc]` tests all 128 high bytes against literal, bracket,
range, negation, class, and dot patterns with exact byte spans, as well as
valid/invalid UTF-8 behavior. Uses one C object for pinned musl/static
velc/owned dynamic PIE. `negative.sh` mutates the real range, gap and byte advance arithmetic
and rejects before object emission. Opt-in `busybox.sh BUILT_BUSYBOX
[target/velc]` relinks offline already-built original 1.37.0 115-profile
C objects against both providers, checks the ELF link manifests and generated
115-applet profile, then runs only the awk tests against isolated synthetic
stdin, no shell, external command, or application files. The two
environment locales do not imply that this BusyBox build enables UTF-8
regex internally; its observed regex behavior is byte-oriented.
