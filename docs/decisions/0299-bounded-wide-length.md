# 0299: Prove the bounded wide length at the C entry

**2027-01-02 · Adopted**

`wcsnlen` takes an unrestricted pointer and a bound. A zero bound returns zero without a loan even for null or a guard pointer. A positive bound borrows initialized words only through the first NUL or the bound, including a short string supplied with `SIZE_MAX`. Carry the exact first-NUL-or-bound postcondition through the executing entry. The existing scalar scan and Arm page-local mask stay on the same routes; preserve the measured loops and name the O2 and I16/V5 premises rather than promoting whole-route Verus termination. Do not change `wcschr` or `wcsrchr`.

Run 53319544566 proved the entry and controls on both CPUs, including both shell source mutants, but the explicit zero branch grew AArch64 `wcsnlen` from 244 to 272 bytes. Reject that runtime version. Construct an empty extent in proof only; the executing entry still calls the original scan for every bound. Check the incorrect zero result and incorrect scanned length in the entry, native static/same-PIE parity next to guard pages, and unchanged owners and runtime objects. `tests/collation-entry/negative.sh` and `tests/widecoll/negative.sh` edit the shared source by text anchors and must still run on CI.

Adopted with run 53323680472: full Verus and three refused wrong versions per
CPU, static and same-PIE guards equal to pinned musl, and every compared object
(100 on AArch64, 113 in each x86-64 profile) byte-identical to the base.
