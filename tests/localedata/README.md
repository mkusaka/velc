Built-in C, POSIX and C.UTF-8 locale data is unchanged. The live
nl_langinfo and nl_langinfo_l front ends share a newly proved concrete
table/slot plan. Verus checks the LC_CTYPE CODESET discriminator,
locale-name fallback, category routing and ordinal bounds into the
actual immutable C-string descriptors for numeric, time and message
data. Rust C string literals supply compile-time NUL termination.
String content remains a separate pinned-musl byte comparison, not
a theorem connecting two independently implemented libraries.

The generated same-object fixture compares every low 16-bit item in
each of the six positive C locale categories; it separately covers
the CODESET ID, deterministic signed/out-of-range items (excluding
invalid negative-category GNU name inputs), every localeconv field
and CHAR_MAX monetary flag, and sampled strerror_l and strsignal
returns. A child thread exercises the native selector while its
parent retains a different explicit locale. Exact per-byte output
is compared before the large raw observation streams are removed.
The test uses no external locale names, files, or user data.
