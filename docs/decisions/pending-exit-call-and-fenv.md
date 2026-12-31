# Check the `_exit` call and four floating-environment accessors

**Decision.** Check the `_exit` relocation and ABI frame through the
already-pinned `_Exit` entry. Decode the floating-environment saves,
loads and rounding selectors, evaluating the modeled operands with the
pinned CI Z3. Use a shared table-driven archive/DSO binding and hash check
for public fixed spans instead of duplicating that loop per family.

**Trial.** Native run 52929590176 supplied both targets' instruction
bytes and `_exit` relocations. Local ELF/archive fixtures rejected a wrong
frame, call target and relocation. The environment queries rejected
changed field order or offset, a wrong default word, and wrong rounding
extraction or update masks. No new tool or runtime input is added.

**Limits.** The call check ends at `_Exit`; normal loader relocation of
the GOT slot and `_Exit`'s own termination premises still apply. The
floating-environment check models architectural register operands and
memory ranges, not hardware traps, reserved FP bits or delivery. The
shared x86 `FNSTENV` exception-masking side effect is part of the scope,
not waived. Other floating-environment functions are outside this batch.
