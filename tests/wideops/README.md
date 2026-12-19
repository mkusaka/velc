# Native wide concatenation, set scans and token state
Provides wcscat, wcsncat, wcsspn, wcscspn, wcspbrk and wcstok on
Linux x86-64 SysV, declared in the native ISO C and POSIX wchar SDK.
All widths, spans and assignments count wchar_t units, not bytes:
only a full 32-bit zero terminates these strings; embedded zero bytes
inside a nonzero unit are ordinary data. Delimiter membership is
exact unit equality. These functions do not use locale folding.

The caller supplies live properly aligned strings, enough destination
capacity including the final wide zero, and the C restrict/nonoverlap
conditions for concat or token writes. Bounded concat need not read
past its n source units, and n=0 reads none. Span inputs may alias:
they are never modified. wcstok has caller-owned state only, skips
any leading delimiters without writing them, overwrites a single
delimiter of a returned token, and sets continuation to the next unit
or null. A fresh nonnull input does not require the old state slot
to be initialized; a continuation does. Changing delimiter sets and
interleaving disjoint tokenizer states are supported. No overlapping
read/write buffer behavior outside C preconditions is asserted.

Verified executable contracts cover max-width append capacity, the
exact payload/terminator write image and untouched cells, maximal
membership/complement spans, pointer/provenance materialization and
the token-plan/image/state relation. Five explicit C adapters model
caller-supplied image extent, unit write, live pointer offset and
pointer-state load/store. Physical allocation, lifetimes, C aliasing
and ABI glue are separate trust premises, not inferred from proofs.
Same-object guards cover the C input/output boundaries, prefix/no-
terminator windows, set aliasing for read-only spans, separator
replacement between continuation calls, and independent tokenizer state.
