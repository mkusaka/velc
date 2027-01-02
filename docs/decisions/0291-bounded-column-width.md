# 0291: Prove the bound and result of wcswidth

**2027-01-02 · Adopted**

The executing C entry takes one unrestricted pointer and a size. A zero size needs no storage. A positive size lends a wide string through its first NUL, or a readable array through the bound; the bound itself can be `SIZE_MAX`. Use the same pinned-musl scalar result as `wcwidth` for each accepted word and the first negative-width word. If no negative width occurred, return the exact sum at the first NUL or bound when representable. For a sum greater than `INT_MAX`, keep -1 (M64; reference signed overflow is undefined). No errno or caller storage is written.

The earlier map omitted O2 because the load was imported via `super::read`. This trial uses an address built with the pinned `with_addr` primitive and the original cell permission instead of a project-local trusted pointer-add body. The existing scan measure decreases at every continued iteration. I14 and U3 are the C storage and erased-argument premises on both native targets.

Check the zero-bound return, negative-width stop and wrong returned sum at their postconditions, the pinned static and same-PIE width matrix, and the native object comparison. Do not take an unmeasured regression or collateral object change. The earlier wide-key trial proved two entries but regressed short Arm calls; its runtime loops are not a dependency of this trial.

The objects compared in run 53304849442 (100 on AArch64, 113 in each x86-64
profile) are byte-identical to the base.
