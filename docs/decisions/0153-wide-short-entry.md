# 0153: Tail-dispatch the x86-64 wide substring entry

**2027-01-01 · Adopted**

Follow-up to [0144](0144-wide-two-way.md). The step 117 entry pushed and
copied the haystack pointer before measuring the needle, then called
`first_short` and jumped back into shared result conversion. Its loop
bytes matched step 116, but the complete call did not. The repaired entry
measures the needle without spilling, handles zero and one word in place,
and tail-jumps to a pointer-returning short scan or the cold long route.
The short route still uses the checked bounded scan. Arm keeps its step
117 dispatch. The review assumption about aligned Arm word blocks (I16)
and the C view and pointer assumptions are unchanged. No new trust.

Refused: separating only the cold call passed `shape2`, but regressed
15 other short x86-64 rows at pad112 (53154400478). Inlining the bounded
scan directly into `wcsstr` passed the short matrix against step 116,
but changed the scan's emitted suffix and missed some of the broader
natural controls (53155680854). Separate tail targets avoid the short
call frame without putting the short loop in the dispatcher.

Run 53156426913 compared static musl 1.2.6, step 116 (with A/A), step 117
and the repair over 20 pinned rotations for `shape2` and 56 present/absent
cases per CPU and layout (haystacks 8, 16, 32, 64; needles 1 through 7).
On x86-64, no short row lost by both 5% and 1 ns against the baselines or
musl in either layout. `shape2` in the default layout was 10.077 ns step
116, 14.459 step 117, 9.340 repaired, 10.135 musl; at pad112 the repaired
10.468 ns was within 1 ns of musl. Arm retains pre-existing short losses
against musl; the unpadded Arm `shape2` difference against step 117 did
not repeat at pad112, and its linked entry instructions are unchanged.

The broader 178-row sweep retains some layout-sensitive differences vs
step 116, including x86-64 eight-word rows at pad112, and old bounded
cases can still lose to musl. The x86-64 isolated linked text is 4,957 B
(−64 from step 117); Arm remains 5,680 B. The guarded 1,025-row wide test
now includes `a^16 b a^15` matching at resumed start 5 before a second
match at 48 (digest `3a4597964aca7267` on both CPUs).
