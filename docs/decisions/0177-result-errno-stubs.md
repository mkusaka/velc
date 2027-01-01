# 0177: Check the errno results of four pinned stubs

**2027-01-01 · Adopted**

Pinned musl 1.2.6 `pathconf` and `fpathconf` use the same selector table.
A known selector does not set `errno`, even when the table returns -1.
An unknown selector returns -1 and writes EINVAL. The pathname and file
number are unused. Both weak utmp pathname names return -1 and write
ENOTSUP without looking at a pathname.

The checked branches use a receipt for the actual operand of the existing
TLS store. A9 supplies the current thread's writable word; E14 on Arm or
E15 on x86-64 identifies it, not its write permission. The receipt does
not describe a later read or another thread. The utmp aliases still need
ELF identity checks and an independent swapped-target refusal.

Check register/word identity and native objects separately from Verus.
Refuse wrong return values, EINVAL replaced with ENOTSUP, an extra write
in a valid selector branch, and ENOTSUP replaced with EINVAL. The existing
Kani wrong version changes the actual raw write on one aligned stack
word without changing the ghost receipt; it does not model live TLS.
Native C fixtures compare the actual errno observations with musl.
