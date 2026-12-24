# Narrow calendar formatting under the built-in locales
The API accepts the supported C, POSIX and C.UTF-8 locale objects. Their
LC_TIME strings, date/time templates, era and alternative digits coincide;
no arbitrary named locale is implied. The public strftime_l is the same
weak alias of a hidden implementation as in pinned musl.
%Z consults timezone-owned immutable storage by identity; an unrelated
tm_zone pointer is never dereferenced. Arbitrary timezone and locale
providers are not introduced here.
The output cursor, final bounded result and terminator index are proven
locally; their physical C memory effects and the locale and timezone owner
lifetimes remain contracts, not whole-function proofs. Both the correct
termination and overflowing-format branches are exercised with a guarded
destination. Existing narrow format output is separately compared.
