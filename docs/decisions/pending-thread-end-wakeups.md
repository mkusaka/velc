# Wake a thread at each release of the thread list, and end a thread without the lock of the keys

**2027-01-01 · Adopted**

## The question
[0121](0121-thread-end-key-lock.md) left two distances from musl 1.2.6. On one processor
or beside busy processes more ending threads waited for the thread list, and a thread
with values took the lock of the keys once for each value.

## What was measured
Detached threads start while two others create and delete keys, for 2.5 seconds or up
to 3000 threads, on 1, 2 and 4 processors, alone and beside busy processes, five runs
of each. The table has the median of the most threads at one time (x86-64: run
53014115872, AArch64: run 53015737282).

| values, processors, busy | x86-64 musl | before | now | AArch64 musl | before | now |
|---|---|---|---|---|---|---|
| none, 1, 0 | 697 | 704 | 1106 | 192 | 201 | 199 |
| none, 1, 1 | 1857 | 3000 | 2012 | 377 | 1074 | 351 |
| none, 2, 2 | 647 | 1011 | 876 | 192 | 677 | 250 |
| none, 2, 4 | 697 | 680 | 760 | 187 | 697 | 275 |
| none, 4, 4 | 348 | 508 | 467 | - | - | - |
| 8, 1, 0 | 1274 | 3000 | 936 | 231 | 3000 | 204 |
| 8, 2, 0 | 953 | 3000 | 68 | 206 | 3000 | 41 |
| 8, 2, 2 | 1138 | 3000 | 607 | 540 | 3000 | 213 |
| 8, 4, 0 | 557 | 3000 | 19 | - | - | - |
| 8, 4, 4 | 1011 | 3000 | 537 | - | - | - |

3000 is the end of the test, not of the pile. The runs scatter: in the third row the five
of x86-64 now reach 1090, musl 739. On one idle processor and in the fourth row x86-64
shows no gain without values; an earlier run (53011950565) had 1115 before and 815 now
in the fourth. With values the threads waited for the key table on idle processors too.

## Why
- **List.** The mark for waiting threads went away with the first release, which wakes
  one. Until that thread ran, others took and released the lock and woke nobody, so
  there was one wakeup for each delay of the scheduler. musl counts the waiting
  threads and wakes one at every release.
- **Keys.** musl reads the table under a read lock, and a release wakes all readers.
  Ours was exclusive and woke one at a time, by the same mark.

These did not help (53006912103, 53007867298, 53000163008): no `rt_sigprocmask` under
the lock, spinning before the wait, leaving the list last, and one lock for all values
of a round (52999528221). musl takes its lock once in a round and again after each
destructor, so 0121 was not exact: ours took more only for values without a function.

## Decision
- The word of the list counts the waiting threads above its lowest bit. One word needs
  no order between two, and loom can search it.
- `take` reads the function of a key without the lock, between two looks at the number
  of deletions of that key. If a deletion ended meanwhile the value is dropped, as if
  the deletion had come first. A value and a function of different uses never meet.
  Each key costs 8 more bytes of zeroed memory.

## Evidence and limits
- orders `list2`, `list3`, `ends2` with six wrong versions; the last also has a handler
  that sets a value of the new key. Verus checks the index and that no null pointer
  is called; the orders of the table are trusted and named in the trust ledger.
- `tests/aarch64/threads/keys.c` changes the function of a key while a thread ends. It
  counts no threads and no time.
- Without a pile nothing changes: a pair of keys takes 188 ns on x86-64 (before 185, musl
  202) and 465 on AArch64 (450, 465), a thread with a value 15.4 us (15.4, 18.1) and
  33.6 us (33.3, 32.9).

## What would change it
musl keeps the list locked until the kernel has ended the thread. With that and the
count, threads are created about as fast as in musl beside busy processes; now it is
1.6 against 13.6 in a millisecond on x86-64 (before 2.0) and 4.6 against 9.1 on
AArch64 (before 3.8) in the third row. It needs another order of the end of a thread, its assembly
and the model in `verification/protocols/thread-life`, and piles up no fewer threads.
