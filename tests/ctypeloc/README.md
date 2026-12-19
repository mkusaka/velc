These three native and provider-free hosted ABI functions return exactly
the observed musl v1.2.6 x86-64 compatibility table. Every table has 384
slots with bias 128, covering signed indexes -128 through 255. The
pinned tables deliberately give zero for EOF, other negative indexes,
and bytes >=128, even in the case-conversion tables. Do not substitute
the glibc case-table policy. No prototypes are added to the public C SDK,
matching the pinned ABI-only surface.

Verus checks the actual const expressions used for all 384 entries of
each compiled table. ASCII classification weights correspond to the
network-order class bits read as x86-64 little-endian unsigned short;
case mappings prove the exact signed-int payload. The bias theorem
covers all addressable signed indexes, and actual raw static storage
backing the immutable outer pointer slots is checked at the ELF and
runtime boundaries. C callers must not write those cells or index
outside the signed domain. No lookup allocates, consults TLS, or
depends on locale configuration.

The test observes every raw output byte and validates both levels of
pointer identity across C, POSIX, C.UTF-8 and a child thread with its own
locale. It links the same original object with pinned musl, native
static and the owned loader, and separately looks up the provider-free
hosted symbols without using a libc fallback. It verifies public strong
symbols and read-only-after-relocation native/hosted pointer placement.
