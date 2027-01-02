# 0304: Share concatenation and alternation node construction on x86-64

**2027-01-02 · Adopted**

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

The shared body saved 1,872 B in each x86-64 layout (53325328312).
All 52 rows passed the joint gate; 12 missed only the ns cap. Largest
match ratio was alternate `backref-miss` +2.84%/+3.151 ns; largest
absolute compile loss was default `compile-join` +1.23%/+38.477 ns.
Static differential and 449 corpus inputs passed with the unchanged
exclusions. Verify 53326135156 and assembly 53326142723 passed; all
3,314 verdicts/premises unchanged, with four explanation changes.
The wrong-kind control 53326174384 changed an alternation to a
concatenation and the first pinned-musl differential row disagreed.

Arm pair 53327646020 saved 1,004 B in each layout and passed behavior
and corpus, but failed all four short compile rows (up to
+6.10%/+28.158 ns), with seven further ns-only misses. Restore the
old Arm inlining policy while keeping the same node code and the
shared x86-64 body. Keep both compile controls. The revised source
also preserves all 3,314 verdicts/premises, with four explanation
changes and no edits to trust or contract inputs.

Revised Arm pair 53329827350 changed no regex size rows and passed
all 52 joint timing rows. Six missed only the ns cap: repeated tags,
backref, backref-miss, short compile and two default mixed-join rows.
Largest ratio +0.61%/+1.428 ns (backref); largest absolute loss
+0.16%/+7.989 ns (mixed join). Static and interpreter differential,
including the existing exclusions, and 449 corpus inputs passed.
Verify 53330721392 and assembly 53329837106 passed.

Revised x86-64 pair 53329847746 again saved 1,872 B per layout, and
all 52 joint rows passed. Eleven missed only the ns cap. The worst
ratio was alternate `backref-miss` +2.92%/+4.124 ns. The largest
absolute loss was default threaded `compile-join` +0.85%/+34.500 ns.
Static differential and the same 449 corpus inputs passed. Verify
53329866165 and assembly 53329857039 passed. The adopted runtime and
harness are identical to the tested tree; there is no independent full
landing CI claim.
