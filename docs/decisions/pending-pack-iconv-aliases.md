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
