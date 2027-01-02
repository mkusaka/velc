# Try packing iconv alias records

**2027-01-02 · Trial in progress**

Keep the built-in and page aliases in their existing lookup order, but
store each spelling, its actual length and its set ID inline. The 81
spellings use at most eleven bytes each; the fixed records take 1,053
value bytes and need no string pointers. The generator checks the
bound. Conversion tables and descriptor packing are unchanged.

The verified lookup still returns the first matching set ID. Check the
nonempty names against their actual lengths, not the padding; keep
musl's case/separator behavior and reject a trailing separator after
the whole spelling. Host reconstruction matched all 81 rows and 3,562
name probes; it is not a native compatibility or speed result. Check
wrong acceptance at the end of a spelling and a wrong returned ID.
Measure both native layouts and pair descriptor open/close as well as
the existing conversion controls. No new trust or ABI change intended.

The first x86-64 verify 53339774229 passed, but attribution 53339781885
could not link `iconv_open`: direct array indexing retained
`panic_bounds_check`. Use the checked load as before. The revised
source has all 3,314 proof-map rows identical. Add open/close rows for
an early alias, Windows-1252 and the last IBM1047 alias, and compare
mixed case, internal separators, trailing punctuation and suffixes.

X86-64 pair 53340144267 saved 1,544 B per layout and passed behavior
and corpus, but failed four default-layout late-open rows (up to
+13.95%/+15.495 ns for Windows-1252 and +11.22%/+20.272 ns for IBM1047).
Four more were ns-only misses. Fold the first input byte once when it
is significant, and skip nonmatching rows. Names starting with a
separator still go through the unchanged spelling comparison. Prove
that skipping can never hide a first match. The first prefilter verify
job (53341683352) stopped at Clippy's `get_first` lint. Check for an
empty input before reading its first byte; leave the contract intact.
