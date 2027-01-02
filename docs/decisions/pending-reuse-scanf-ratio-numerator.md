# Try reusing the parsed numerator for the narrow floating quotient

**2027-01-02 · Trial in progress**

X86-64 attribution leaves 5,106 bytes of `numeric` in `fscanf`.
Once the range and exact-overflow decisions have read the numerator,
its words are dead apart from division and the remainder. Reuse them
instead of cloning them into a separate limb array when shifting the
denominator. The caller has already saved the end position; the later
range and flag decisions still use the same sign, remainder and policy.

Keep the shifts, verified limb operations, decimal guard, and rounding
unchanged. This does not outline the numeric fallback, share the binary80
ring, or change the compact admission. Measure the five floating roots
and qualify native rounding, flags, end position and speed in both
layouts. No new trust, ABI change or AArch64 code change intended.

X86-64 attribution 53337401010 grew `fscanf`, `sscanf`, `strtod` and
`wcstod` by 96 text bytes in each layout; `strtold` was unchanged.
The full proof-map rows were identical. This version copies a shifted
numerator back over itself; try keeping the shifted destination only
on that path, borrowing the existing numerator on the other path.
