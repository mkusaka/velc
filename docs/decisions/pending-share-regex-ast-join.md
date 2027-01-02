# Try sharing concatenation and alternation node construction

**2027-01-02 · Trial in progress**

LAND 129 attribution has separate `Ast::cat` and `Ast::union` bodies:
299 bytes each on x86-64 and 284 bytes each on AArch64. Both inline the
same checked node lookup, submatch count and allocation. Share one
out-of-line body with a direct kind selector. Keep operand order,
absent-left handling, error propagation and allocation order unchanged.

Use native static attribution, parser and capture differential checks,
and the same paired match rows on both layouts. Add compile/free rows
for a short concatenation and for a pattern that combines alternation,
concatenation, brackets and bounded repetition. This is a change in
ordinary Rust node construction, not in the existing proof of the
allocator or the tag writers. No new trust or C ABI change intended.
