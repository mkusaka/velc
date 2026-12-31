# 0086: Check the emitted stdio variadic frames as ABI cursors

**2026-12-31 · Adopted**

**Decision.** Decode the linear frame setup, stores and teardown from the
shipped bytes, and compare the reachable argument slots with the SysV and
AAPCS64 cursor definitions in the existing Z3 check. Bind the helper call,
public entry and variadic aliases before accepting the canonical SHA-256.
The v-entry remains a C-ABI boundary, not part of this model.

**Trial.** LLVM assembly and ELF linking with stub v-entries reproduced all
ten distinct frame bodies. An initial encoding compared pairs of absolute
64-bit addresses to check the frame intervals. It took several seconds per
CPU even with these small fixtures. With SP at least the frame extent,
translating in-range relative write intervals cannot wrap, so disjointness
and the footprint can be checked on those intervals. The separate pointer,
alignment, register and cursor obligations still use 64- or 128-bit SMT
terms. The revised fixture check took about 0.2 s per CPU with exploratory
Z3 5.5.0. The production job uses its own pinned solver and actual library.

**Controls and limits.** A wrong cursor, spill, overflow address, argument
register or frame allocation is SAT; index, export, call and hash changes
are refused. Unwinding, helper behavior and the source language's argument
validity rules are outside the model. Revisit when the frame or C ABI
changes, or when a general instruction model can check it at comparable cost.
