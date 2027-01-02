# Native Linux wide character predicates, classes and case mapping

Sources: a local, exact musl v1.2.6 oracle at commit
9fa28ece75d8a2191de7c5bb53bed224c5947417, compiled static against that release.
The musl changelog records character class/case data updated to Unicode
12.1.0 (WHATSNEW, line 2174); this table is defined by the versioned libc
observable, not a claim to implement every property of that Unicode release.
The oracle result and run-length-compressed source are reproduced by
`MUSL_CC=... python3 source/generate.py --check`. The generator stores each
interval's inclusive end and property index in one word. The indexed mask
takes two bytes, alongside two byte indices into a shared case-delta palette.
The generator checks that decoding reproduces every oracle interval, and the
search decodes the properties only after it finds the containing interval.
Plain Rust constant evaluation rejects malformed bounds,
ordering, masks and case deltas. Verus certifies the packed partition
and checks the decoder, binary search, and `iswctype`'s returned class bit.
See integrated THIRD_PARTY_NOTICES.md for musl's MIT notice. No musl code,
runtime, or shared library is linked into production.

Native C and C.UTF-8 use the same wide classifier and case-mapping behavior
(as pinned musl does) but different single-byte conversion behavior. There
is no custom or language-dependent case/class tailoring, wide collation,
full multi-code-point case mapping, or out-of-process locale service.

The actual binary search is machine-checked for termination, bounds,
successful interval containment and exclusion on a miss under the ordered
table invariant; actual mask, delta and byte/escaped-code-unit conversion
decisions are checked. Exact table-vs-oracle runtime correspondence is
tested over all 0x110000 numeric code points in both built-in locales,
plus higher invalid values, POSIX descriptors and _l aliases. The C pointer
/locale ABI and generated table accuracy are external assumptions.
The no-progress mutant fails before output; unchanged upstream
clocale_mbfuncs exits 0 on static pinned musl and static velc.
