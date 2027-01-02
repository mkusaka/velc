# 0219: Use a compact binary128 decimal workspace for moderate exponents

**2027-01-02 · Adopted**

The step 126 survey (53213285028) measured the Arm `snprintf("%.18Lf",
0.125L)` row at 289/290 ns versus musl 254/260. Velc reserved and cleared
5,144 bytes before conversion. The wide workspace is necessary for the
binary128 exponent extremes, not for values near one.

For normal exponents -32 through 32 the normalized seed shifts by -60
through 4. The seed takes at most twelve groups including a spare, a
right shift appends at most seven groups, and rounding can add a carry.
Keep 24 groups in the compact workspace; a longer exponent keeps the
original frame in a separate function. The Verus selector checks the
exponent and group arithmetic; it does not prove the full decimal engine.
The same conversion and rounding, and the same binary64, x86-64 and
hexadecimal paths remain. No new trusted body.

Native paired trial 53214604658: the Arm survey row fell 288/287 to
179/180 ns against musl 254/260. The scientific and high-precision cases
also improved; neighboring and extreme exponents and the binary64
control showed no two-layout regression. The compact ABI differential
checks both dispatch edges, rounding modes, formatting, destination
truncation and status on static and owned PIE links against musl.
The first exact attempt (53215948740) found the selector's workspace
constants were outside `verus!`; keep the same constants inside it. The
initial base also had unrelated contract-table drift on x86-64 and a
stale derived trust ledger; neither is a change to this slice. On the
updated base 53219582717 proved the Arm selector but Clippy refused the
range idiom. Keep the same bounds with an early return.
