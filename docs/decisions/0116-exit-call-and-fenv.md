# 0116: Check the `_exit` call and seven floating-environment accessors

**2026-12-31 · Adopted**

**2026-12-31 · Adopted**

**Decision.** Check the `_exit` relocation and ABI frame through the
already-pinned `_Exit` entry. Decode the floating-environment saves,
loads, rounding selectors and exception-flag updates, evaluating the modeled
operands with the pinned CI Z3. Use one table-driven archive/DSO binding and
hash check for fixed spans, public or private, instead of one loop per family.
With it the plain I/O bridges ([0112](0112-plain-io-bytes.md)) are now tested
to be private: hidden in the archive, and without a dynamic symbol in the
interpreter. That had been stated but not checked.

**Trial.** Native runs 52929590176, 52942695211 and 52942699043 supplied both
targets' instruction bytes and the `_exit` relocations. Local fixtures
rejected a wrong frame, call target and relocation. The environment queries
rejected changed field order or offset, a wrong default word, wrong rounding
extraction or update masks, wrong flag masks and a lost x87 flag. The public
control of the archive index could not read `_exit`, whose body has a
relocation, so that entry has its own. No new tool or runtime input is added.

**Limits.** The call check ends at `_Exit`; normal loader relocation of
the GOT slot and `_Exit`'s own termination premises still apply. The
floating-environment check models architectural register operands and
memory ranges, not hardware traps, reserved FP bits or delivery. The
shared x86 `FNSTENV` exception-masking side effect is part of the scope,
not waived. `__flt_rounds`, `feholdexcept`, `feupdateenv` and the two
`fexcept_t` functions are outside this batch.
