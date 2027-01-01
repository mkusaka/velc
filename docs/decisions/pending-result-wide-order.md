# Pending: Record the wide comparison results

**2027-01-01 · Adopted**

Pinned musl 1.2.6 returns -1, 0 or 1 for `wcscmp` and `wcsncmp`, at
the first unequal pair, shared zero or (for `wcsncmp`) its bound. Wide
collation in this release uses that same comparison, including the locale
entry; it does not read the locale object. The checked `lex_answer`
identifies the unique stopping position and returns the corresponding
order. On x86-64 a `wchar_t` word is signed; on AArch64 it is unsigned.
The executing target-specific comparison matches that distinction.

I14 lends stable initialized pairs only through the decision, allowing
overlap and requiring no words for a zero bound. O2 covers the checked
in-bounds scalar address calculation; U3 erases the view and loans.
No new pointer-safety premise or code is introduced. The weak `wcscoll_l`
name must resolve to the checked `__wcscoll_l` owner in the archive and
DSO. Test a wrong owner and wrong entry results; compare signed/unsigned
boundary words and bounds natively against pinned musl.
