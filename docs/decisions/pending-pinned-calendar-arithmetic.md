# Pending: Match the pinned calendar arithmetic at both archive entries

**2027-01-02 · Trial**

`__month_to_secs` and `__year_to_secs` are archive C names, not dynamic exports or installed SDK declarations. The month entry takes any two `int` words (the leap selector is true for any nonzero word); its pinned table is defined for months 0–11. The year entry takes any `long long` and one optional writable `int` slot; it needs the slot only when the reference arithmetic is defined. Keep the existing zero/no-store behavior outside the defined domain.

Prove the executable Gregorian epoch result and leap flag equivalent to each branch of musl 1.2.6, including the fast signed-shift branch, negative 400-year-cycle remainders, and century exceptions. The signed shift rounds down on the pinned native toolchains. Within the checked 32-bit intermediate domain, the 64-bit products and sums fit; conversely the reference long multiplication must fit before its signed result can be compared. Retain the literal month table as the reference for the public postcondition.

The first two runs (53309874487 and 53311356440) rejected ambiguous integer literal types in the specification before proving either entry. Use mathematical `int` for the table and the leap adjustment. Carry the inherited core import-order repair rather than bypassing the Arm lint. Run the pinned static legacy fixture and owner audit, and refuse a one-day shift at each C result. In the shared libraries these names must remain local; same-PIE parity does not apply to direct calls of the hidden helpers. The runtime objects and entry/visibility records must not change.
