# 0282: Check native leaf adapters and timer handles

**2027-01-02 · Adopted**

Scope: Linux LP64, x86-64 and AArch64 separately. Compare the shipped
entries with the musl 1.2.6 stat, IPC, locale, semaphore and timer sources.
The 19 names were not COMPLETE on either target at the post-repair base.

Use the real entry up to a native instruction or the common C delegate.
Do not claim the delegate's implementation, kernel layouts, cancellation,
concurrent updates, or atomic ordering. See `docs/assumptions.md` for the
bounded checker, Rust model, stubs and toolchain assumptions.

Check semaphore writes starting from both untouched and canary storage;
observe a symbolic word instead of imposing a loop bound on callers. The
count output is writable but need not be initialized, and the musl count
prototype rules out overlap with the semaphore. Use named wrong-body
controls for the semaphore words, dispatch, locale values and timer mark.

The original focused trial passed, but run 53269568973 stopped at Kani's
initialization pass for stat and timer and an unsupported static `Option`
layout in `ftok`. Keep initialization checking: replace exact unreachable
or stubbed instructions by failing traps in the staged checker copy and
record stub observations in scalar words. Run 53271448740 passed stat and
ftok, but the timer found the same unsupported layout in the shared raw
errno recorder. Represent its presence bit and errno as separate words.
No compilation stop is a refusal.

Stat adapters check an observed byte before and after optional delegate
writes on either return path, including overlaps with the path. Native
ELF checks pair `fstat`/`fstatat` with their hidden delegate bodies and
reject a cross-pair target. A failing `ftok` delegate
may write part of its local stat image. Check errno separately from the
result of each delegate. The locale selector covers every static object
and a live allocated locale, with arbitrary category-map words. A
mutation referring only to the default-ctype object must be refused.
Timer models use direct kernel IDs or live tagged owner records, permit
arbitrary non-null callback address words, and check only local effects.
A catalog audit found that 7c3e30b9 had put all 26 new controls in the
x86-only list. The earlier Arm positives therefore do not prove those
refusals. Register the unchanged controls in the shared list and require
the same 26 on both CPUs. Focus includes every staged boundary helper
user, including filesystem and cleanup. The defaults also exercise the
shared runner command on both architectures.
