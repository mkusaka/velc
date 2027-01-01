# Verify the wide classifier forwards and their locale aliases

**2027-01-01 · Trial**

Verify the 12 fixed-tag classifiers, their 12 locale forwards, and the
generic `__iswctype_l` forward against the shared `class_answer` contract.
The locale pointers are unused and keep the same C ABI. No custom locale
lookup or case-conversion route is included. Keep the original weak ELF
bindings and independently check each against its verified body in the
archive and owned DSO before claiming the alias verdict. The hosted DSO
is not the owned C surface; replacement definitions are not proved.

The small x86-64 probe initially refused `core::ffi::c_void` in verified
code (53144408972). The same unused pointer passed as `*mut u8`, and the
probe's weak symbol matched the verified body (53144629913). Each of the
25 C bodies has a wrong-result control; the alias checker also compares
`iswalpha_l` against the deliberately wrong `__iswdigit_l` target. The
boundary inventory also records the preceding lookup group's `packed_rows`
opacity; that marker limits unfolding and introduces no assumption.

Object baseline: `cb0eb7e6c54b5cc237c065120073c7f6d792ebd6ee2f33a88c299cc1ebe2eb82`.
`tests/wctype/smoke.c` calls the classifiers and their `_l` variants in
both built-in locales; the native alias check connects those public names
to the `__` bodies. No new executable trust or C precondition.

The step 115 merge keeps its target-scoped H2/I33/U3 text, completed-refusal
check and generated tables/review pins. The census assertion controls now
require a completed failure and a diagnostic in the exact edited file,
just like the result controls. Tests exercise signalled and successful
runs with stale failure diagnostics; neither can count as a refusal.
