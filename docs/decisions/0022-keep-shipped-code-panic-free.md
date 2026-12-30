# 0022: Keep shipped code panic-free

**2026-12-27 · Adopted**

**Context.** A freestanding C library must not depend on Rust panic handlers.
`-Cpanic=abort` is not removal of an aborting edge.

**Tried and found.** LLVM kept an index check in proved `fputws`. Its panic
symbol had no provider, so `libc.so` did not link. The fix used the proved
bound for the access rather than expecting the proof to guide LLVM. The
Vest experiment also emitted calls to panic paths.

**Good.** Verus establishes the bound, and the object/link check establishes
that a panic dependency is absent. The two checks answer different questions.

**Bad.** Removing a check without proving its range would create a new
unsafe boundary. One object comparison does not detect a future lowering
change on the other target.

**Decision.** Keep shipped objects panic-free. Check for panic dependencies
in the emitted code; only use unchecked access with a matching proved bound
or an explicit reviewed boundary. Do not add a panic implementation to make
an unexpected path link.

**Revisit if** the compiler reliably removes the relevant edge on both
targets; keep the link and proof checks if the implementation simplifies.

**Evidence.** Commit `d50eac08`, [wide stream source](../../crates/velc-stdio/src/wide_streams.rs),
[proof library trial](../porting/proof-libraries.md#vest-rejected-for-dns-messages).
