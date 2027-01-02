# Trial: native leaf adapters and timer handles

Scope: Linux LP64, x86-64 and AArch64 separately. Compare the shipped
entries with the musl 1.2.6 stat, IPC, locale, semaphore and timer sources.
This trial registers focused harnesses without promoting their names.

Use the real entry up to a native instruction or the common C delegate.
Do not claim the delegate's implementation, kernel layouts, cancellation,
concurrent updates, or atomic ordering. See `docs/assumptions.md` for the
bounded checker, Rust model, stubs and toolchain assumptions.

Check semaphore writes starting from both untouched and canary storage;
observe a symbolic word instead of imposing a loop bound on callers. The
count output is writable but need not be initialized, and the musl count
prototype rules out overlap with the semaphore. Use named wrong-body
controls for the semaphore words, dispatch, locale values and timer mark.

The earlier draft runs were not on this tree. Before claiming COMPLETE,
check delegate errno and partial effects, writable aliases, live locale
selectors, and timer callback addresses; a fixed representative is not a
valid frame for those fields. Keep both architecture verdicts independent.
