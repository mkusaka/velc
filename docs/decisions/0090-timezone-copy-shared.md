# 0090: Keep timezone's copy and fill shared

**2026-12-31 · Refused**

**Refused.** Do not replace timezone's calls to shared memory routines to make
only the isolated `mktime` link smaller.

## Trial

[The trial](https://github.com/mkusaka/velc/commit/13b9041a8844db891321779b2aef92a9603dbed42b9103b48fd68471e8df7bab)
replaced the pathname and cache-key copies with a proved private byte loop.
The loop removed `timezone.o`'s `memcpy` reference; its `memset` reference
remained. Native [paired runs](https://github.com/mkusaka/velc/actions/runs/52918463169)
against the land-102 parent and musl 1.2.6 measured:

| Target | `timezone.o` text | Static `mktime` text + data (musl) |
|---|---:|---:|
| AArch64 | 12,343 → 13,183 B (+840 B) | 19,596 → 19,224 B (11,064 B) |
| x86-64 | 13,957 → 15,127 B (+1,170 B) | 23,051 → 22,026 B (10,114 B) |

The [repeat](https://github.com/mkusaka/velc/actions/runs/52919034480) confirmed
both isolated size wins in two link layouts; the initial x86-64 refresh
slowdown did not reproduce with the identical-binary timing control.
The native timezone differential passed on both targets. The refusal is about
size in other links, not a failed proof or differential.

## Why refuse it

The link saves bytes only when dropping the shared `memcpy` member. The private
loop grows the timezone object regardless. When another caller already retains
`memcpy`, or in `libc.so`, the shared routine remains and the loop is extra
code. The isolated size benefit does not predict those links. Musl also uses
`memcpy` here.

The [link-only cut controls](https://github.com/mkusaka/velc/actions/runs/52916261622)
put the isolated `memset` footprint at 420 B on AArch64 and 432 B on x86-64.
That was not a working replacement. Refuse the same substitution for fill:
it would trade shared code for private code on the strength of a link that
otherwise would not need the shared member.

Revisit if a change makes `timezone.o` itself smaller. Measure the isolated
`mktime` link, a static link already using the memory routine, and `libc.so`
on both targets before taking it. Keep the file-refresh, transition and errno
behavior, proofs and paired speed checks.
