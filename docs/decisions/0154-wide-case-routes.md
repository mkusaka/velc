# 0154: Prove native wide case conversion and its locale forwards

**2027-01-01 · Adopted**

Use the verified Unicode interval lookup and signed case deltas for
`towlower` and `towupper`; return the original input on a miss. `towctrans`
compares only the descriptor's address: tags 1 and 2 select upper and
lower conversion, respectively; other tags return the input. No descriptor
or unused locale pointer is read. The three locale entry bodies forward
only, and their weak ELF names must match the verified bodies in the native
archive and owned DSO. O1 is the only added boundary and there is no new C
precondition. `map_or_case` retains the pinned Rust `Option::map_or` call;
only its `Some`/`None` dispatch is trusted, not the verified case closures.

The small x86-64 closure and raw descriptor-address probe passed
(53150649070). A verified `match` then changed AArch64 object scheduling
(53155618016); changing arm order, using `map().unwrap_or()`, and moving the
match into a generic helper did not restore equality (53156454760). The
pinned and current upstream vstd lack `Option::map_or`. `Result::map_or`
through `ok_or(())` verified on x86-64 (53160889931) but also changed the
Arm object. The narrow option adapter verified in a small x86-64 probe
(53160574891); both inline versions matched the full Arm `wctype.o`
(53160740366). Use `#[inline]`. Each of the six Rust entry bodies has a wrong-result control;
the alias check also rejects the upper-case entry as a lower-case target.
`tests/wctype/smoke.c` calls the case functions and locale forwards across
the whole codepoint domain; `tests/aarch64/gaps/characters.c` exercises
numeric `towctrans` tags. Baseline for whole-object comparisons:
`b73228e82d524e788fd5b15104b335f536131363f200f638cacfaf3f666ee98b`
(`origin/work/land-118b`, without the withdrawn `wcsstr` changes). The
first x86-64 proof and whole-object trials (53153188344, 53153194272)
passed on the source-identical predecessor of this base.
