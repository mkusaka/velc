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
`b73228e82d524e788fd5b15104b335f536131363f200f638cacfaf3f666ee98b`
(`origin/work/land-118b`, without the withdrawn `wcsstr` changes). The
first x86-64 proof and whole-object trials (53153188344, 53153194272)
passed on the source-identical predecessor of this base.
