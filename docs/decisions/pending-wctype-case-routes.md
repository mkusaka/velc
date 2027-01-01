# Prove native wide case conversion and its locale forwards

**2027-01-01 · Trial**

Use the verified Unicode interval lookup and signed case deltas for
`towlower` and `towupper`; return the original input on a miss. `towctrans`
compares only the descriptor's address: tags 1 and 2 select upper and
lower conversion, respectively; other tags return the input. No descriptor
or unused locale pointer is read. The three locale entry bodies forward
only, and their weak ELF names must match the verified bodies in the native
archive and owned DSO. This adds no trusted body or C precondition.

The small x86-64 closure and raw descriptor-address probe passed
(53150649070). Keep the original closure evaluation shape and native
routing. Each of the six Rust entry bodies has a wrong-result control;
the alias check also rejects the upper-case entry as a lower-case target.
`tests/wctype/smoke.c` calls the case functions and locale forwards across
the whole codepoint domain; `tests/aarch64/gaps/characters.c` exercises
numeric `towctrans` tags. Baseline for whole-object comparisons:
`c6b56cc1b0d2d9329f477bcbdc6aba54c76384f7695184e90d9093a22ba4bf40`.
