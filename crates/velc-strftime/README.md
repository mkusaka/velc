# Static Linux x86_64 strftime
C/POSIX date, time, weekday/month, week number and ISO year, composite
formats, literal control characters, POSIX offsets, zone names from a valid
velc tm and epoch seconds. Supports E/O modifiers (C data), numeric and
year modifiers -/_/0/+ and decimal width (applied to C/F/G/Y as in musl).
Unknown directives fail and NUL-terminate the produced prefix if space
exists. Active C/C.UTF-8 use the same ASCII date data. The locale-object API
strftime_l is intentionally not exported: current integrated locale support
has no concrete locale_t creation/selection contract. tm_zone input, if
actually consulted, must be null or a valid runtime name. Arbitrary custom
tm_zone pointers and out-of-contract calendar fields are not part of parity.
Only depends on velc timegm, errno and possibly compiler-emitted core
memory helpers. No host libc is linked.

bash check.sh with the pinned dependencies compares the recursively expanded
formats, truncation bytes/canaries, widths/overflow errno, ISO dates and zone
output across 5 actual timezone configurations, and tests guard-page
boundary cases from the same C object. Complete binary records compare
byte-for-byte (303849000 bytes). Rustc/Verus object equality, Clippy and ELF
closure are required. Eight executable Verus units cover output positions
and terminator, digit conversion, format-byte classification, width
overflow, signed year padding, and exact ISO week math. A mutation that
misclassifies week 52 fails before object emission. Raw C buffers, pointer
lifetime, platform ABI, recursive format semantics in full and physical
writes are explicit trust/non-proven boundaries.
