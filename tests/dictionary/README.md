No new APIs or codecs are introduced. The wctype/wctrans ABI entrypoints
now use a verified exact byte dictionary search, including first match
and zero on nonmatch; the locale-specific aliases retain their pinned
co-addressed behavior. C strings are borrowed under the ordinary readable
NUL-terminated lifetime contract. The descriptors are opaque numeric
tags, never string pointers or allocations.

The supported iconv names retain the existing finite canonical alias
dictionary. Verus checks the actual byte normalization and first match
against the recursive specification, including significant character
classification, case folding, permitted skipped prefix/interior bytes
and rejection of excess trailing input. No new codecs, transliteration or
extended alias promise. The live packed descriptor and close routing prove
odd nonallocation tags and the null/BAD classification; temporary allocator
alignment, original descriptor lifetime, external C extents and double
close remain normal C validity boundaries, not proved effects.

Guarded native pairs compare wctype/wctrans descriptors, recognized lookup
effects, unknown/case names, every byte replacement and truncated prefixes
for all dictionary entries in each locale. Iconv additionally checks
encoding and decoding using its full supported dictionary with case
mutations, positive/negative punctuation positions and real open/close.
Static and actual owned PIE use the same original test objects as musl.
No external data or full codec claim.
