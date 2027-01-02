# Try sharing each typed buffer growth path

**2027-01-02 · Trial in progress**

Keep the in-capacity `Buf` path inline and share the actual growth call
among uses of each element type. Do not change allocation sizes, flags,
failure handling, or the ownership proof. The regex compiler, tagger and
both match engines use `Buf`; interfaces and account lookups also use it.

Measure whether repeated growth code leaves the static regex link rather
than merely moving to separate sections. Include both compilation/freeing
and matching in native timing. Check the existing growth mutants and the
other `Buf` users before adoption. This trial does not revisit sharing
match-engine tag writes or dropping unwind tables.
