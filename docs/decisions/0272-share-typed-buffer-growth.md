# 0272: Keep typed buffer growth inline on x86-64

**2027-01-02 · Trial not adopted**

Share the actual `Buf` growth call among uses of each element type while
keeping the in-capacity path inline. Allocation sizes, failure handling,
and the ownership proof were unchanged. Regex compilation and matching,
interface enumeration, and account lookups use this buffer.

Native x86-64 size probes (53263082118, confirmed in 53263709744) saved
480 allocated file-backed bytes in each regex layout. Text fell 1,184 B;
read-only unwind and initialized data grew 624 B and 80 B respectively.
BSS and pinned musl sizes stayed unchanged. Ten emitted growth bodies
serve the linked element types, with several identical layouts coalesced.

Native x86-64 timing (53263709744) rejected 46 of 56 rows beyond both
prior limits: all 28 compile/free rows and 18 matching rows. The largest
compile slowdown was +30.72% and the largest compile increase was
+234.586 ns, on different workloads. Back-reference matching lost up to
+21.14% and +23.754 ns. Regex differential tests and saved corpus replay
reached timing; the account/network static fixtures passed (53263760379).

Scoped x86-64 verification (53263092024), focused growth wrong versions
(53263258395), and assembly checks (53263262948) passed. All 3,314 source
verdict and assumption rows were unchanged. No trusted body was added.
AArch64 size job 53263087149 passed; its size rows and the independent
AArch64 pair and assembly runs have not been inspected. No AArch64
qualification is claimed.

The frequent x86-64 losses rule out the shared variant. Do not ship its
runtime or harness changes. Revisit only with a growth route that preserves
both compile/free and matching time on the targets where it changes code.
