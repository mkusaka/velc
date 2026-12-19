# Wide substring search: true single-word early hit
The x86-64 wchar_t APIs wcsstr/wcswcs now use the already checked first
wide-word search for a one-word needle. The old branch first determined
the entire haystack length before testing any candidate. Empty needle
returns the input pointer; multiword first matching window is unchanged.
Single-word search stops at the first hit or NUL and does not first walk
to the end. Multiword worst-case time remains quadratic.

The actual exported postconditions express first matching word/window
or absence, successful pointer address equal to the source plus four
times the checked index, and source provenance. The bounded associated C
view, load, and raw pointer materialization are still trusted boundaries;
the new no-wrap premise of the associated view and conditional pointer
address model are explicitly part of those audited adapters. The same
export names and aliases are retained. Two real source mutants choose
the last occurrence or offset the first pointer and must fail before
object emission.

The private fixture checks both symbols against an independent C oracle
for 116,029 cases, including all short sequences over two ASCII and
both extreme signed wchar_t words, empty and too-short needles, first
and last possible hits, absence, page-length words, and unchanged errno.
Both strings terminate immediately adjacent to private inaccessible
pages across the exhaustive cases. Static providers share one C object;
the same unchanged PIE executes using each owned interpreter. No ambient
files, locale or external process contact.

The two historical APIs are distinct ELF code addresses in pinned musl.
velc provides two named per-entry text sections. wcsstr owns the checked
implementation and wcswcs tail-calls it. The static and dynamic tests
check actual ELF values rather than asking a C compiler to compare
addresses it may assume are unequal. Link-section syntax is restricted
to exact matching names; no new proof exemption is introduced.
