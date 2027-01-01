# 0126: Wake a thread at each release of the thread list, and end a thread without the lock of the keys

**2027-01-01 · Adopted**

## The question
[0121](0121-thread-end-key-lock.md) left two distances from musl 1.2.6. On one processor
or beside busy processes more ending threads waited for the thread list, and a thread
with values took the lock of the keys once for each value.

## What was measured
Detached threads start while two others create and delete keys, for 2.5 seconds,
or until 20000 were started or the stop threshold of 3000 at one time is reached. On
1, 2 and 4 processors, alone and beside busy processes, there are five runs of each
case. The table has the median of the most threads at one time (x86-64: run 53014115872, AArch64: run 53015737282).

| values, processors, busy | x86-64 musl | before | now | AArch64 musl | before | now |
|---|---|---|---|---|---|---|
| none, 1, 0 | 697 | 704 | 1106 | 192 | 201 | 199 |
| none, 1, 1 | 1857 | 3004 | 2012 | 377 | 1074 | 351 |
| none, 2, 2 | 647 | 1011 | 876 | 192 | 677 | 250 |
| none, 2, 4 | 697 | 680 | 760 | 187 | 697 | 275 |
| none, 4, 4 | 348 | 508 | 467 | - | - | - |
| 8, 1, 0 | 1274 | 3009 | 936 | 231 | 3021 | 204 |
| 8, 2, 0 | 953 | 3013 | 68 | 206 | 3029 | 41 |
| 8, 2, 2 | 1138 | 3013 | 607 | 540 | 3028 | 213 |
| 8, 4, 0 | 557 | 3022 | 19 | - | - | - |
| 8, 4, 4 | 1011 | 3021 | 537 | - | - | - |

The stop threshold does not cap observations. The runs scatter: the fourth row had 1115 before and
815 now in another run (53011950565). One idle x86-64 processor got worse without
values: 932 after 798 there, 1106 after 704 here, musl about 700. Why is not known.

The table leaves out two parts of those runs. Without values on idle processors every
pile stayed small (medians of musl, before and now: x86-64 46, 53, 62 on 2 and 15, 16,
16 on 4; AArch64 31, 36, 50 on 2). The rows for 8 values of keys that have a function
(musl, before, now, processors and busy processes in brackets):

- x86-64: 1176, 3004, 871 (1, 0); 648, 2262, 52 (2, 0); 1256, 3037, 816 (2, 2);
  420, 3008, 15 (4, 0); 938, 3030, 442 (4, 4).
- AArch64: 207, 3008, 207 (1, 0); 228, 3037, 43 (2, 0); 559, 3016, 222 (2, 2).

## Why
- **List.** The mark for waiting threads went away with the first release, which wakes
  one. Until that thread ran, others took and released the lock and woke nobody, so
  there was one wakeup for each delay of the scheduler. musl counts the waiting
  threads and wakes one at every release.
- **Keys.** musl reads the table under a read lock, and a release wakes all readers.
  Ours was exclusive and woke one at a time, by the same mark.

Alone these helped little or not (52999528221, 53000163008): no `rt_sigprocmask` under
the lock, spinning before the wait, leaving the list last, keeping it locked until the
thread is gone, and one lock for all values of a round. musl locks once in a round and
again after each destructor, so ours took more only for values without a function.

## Decision
- The word of the list counts the waiting threads above its lowest bit.
- `take` reads the function of a key without the lock, between two looks at the number
  of deletions of that key. If a deletion ended meanwhile the value is dropped, as if
  the deletion had come first. Each key costs 8 more bytes of zeroed memory. The number
  has 32 bits: any positive multiple of 2^32 deletions of one key between the two looks
  would go unseen.

## Evidence and limits
- orders `list2`, `list3`, `ends2` with six wrong versions; the last also has a handler
  that sets a value of the new key. Verus checks the index and that no null pointer
  is called; the orders of the table are trusted and named in the trust ledger.
- `tests/aarch64/threads/keys.c` changes the function of a key while a thread ends.
- Without a pile nothing changes: a pair of keys takes 188 ns on x86-64 (before 185, musl
  202) and 465 on AArch64 (450, 465), a thread with a value 15.4 us (15.4, 18.1) and
  33.6 us (33.3, 32.9).

## What would change it
Beside busy processes threads are created slower than in musl: 1.6 against 13.6 in a
millisecond in the third row on x86-64 (before 2.0), 4.6 against 9.1 on AArch64 (3.8).
musl keeps the list locked until the kernel has ended the thread. With that too a trial
had 13.2 and 8.0 (53006912103, 53007867298) and no smaller piles. It needs another order
of the end, its assembly and the model in `verification/protocols/thread-life`.
