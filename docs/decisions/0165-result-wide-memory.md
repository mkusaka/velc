# 0165: Prove the C results of wide memory search and comparison

**2027-01-01 · Adopted**

For a valid array, `wmemchr` returns null or the first matching element
with the input pointer's provenance. `wmemcmp` returns zero for equality
or the order of the first unequal pair: signed `wchar_t` on x86-64 and
unsigned on AArch64. musl 1.2.6 returns -1 or 1 on a mismatch. Neither
entry reads on an empty span; retain the existing impossible-size guard.

Carry the caller's actual read permission through the C entry. The ghost
map is keyed by the native element pointer and holds shared references to
initialized cells. An element in both input spans uses the same shared
permission; comparing a range with itself or a shifted view needs no
non-overlap premise. The live pointer read and the result use that same
permission. This removes the two result paths' calls to `show` and adds
no trusted body. C passes no ghost state under U3.

Keep the native scans, address arithmetic and result branches. A wrong
result address and a comparison with swapped live inputs must fail the
result conditions. The native fixture covers guarded endpoints, first
matches, both orders of shifted overlapping input, and self-comparison.
The first combined verifier trial stopped at rustfmt's import order
(53172078711). The next refused a trigger on the locally bound address
(53172615307); trigger on the explicit address projection instead.
Validate both targets on the combined result-C tip.
