# 0172: Prove the pinned null record results

**2027-01-01 · Adopted**

musl 1.2.6 `src/legacy/utmpx.c` returns null from the four record
queries/updates without inspecting the arguments or setting `errno`.
State the exact null pointer, not just address zero. This does not claim
that other libcs implement an empty record store or that these stubs
store records. The four legacy spellings inherit the result only after
native ELF identity checks bind them to those bodies.

Keep the native code and refuse a nonnull operand at each actual return.
Run the native `tests/utmp` fixtures, the targeted archive/DSO identity
checks, and a swapped record alias on the combined result-D tip.
