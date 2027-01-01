# 0129: Take another round at the end of a thread only if a value was set, as musl

**2027-01-01 · Adopted**

## The question
The end of a thread took another round only after a round with a call of a destructor. A
value that a signal handler put into a slot which the round had passed, in a round
without a call, got no destructor, where musl calls it. The test failed so on the library
without the change (runs 53033404732, 53033416281).

## Decision
`pthread_setspecific` marks the thread record when it writes another value, in the word
that musl calls `tsd_used`, and a round begins only if the mark is there. A thread that
set no value reads no slot. This is the flag that
[0121](0121-thread-end-key-lock.md) did without; the rounds of
[0126](0126-thread-end-wakeups.md) are otherwise unchanged.

## Evidence and limits
- `tests/aarch64/threads/keys.c` makes the case step by step with `ptrace`. It passes with
  the change (53044940037, 53044951775).
- On one processor a thread costs the same, medians in ns without a value and with one:
  x86-64 10366 and 10764 before, 10533 and 10702 now (53045633175); AArch64 32276 and
  32652, 32193 and 32362 (53046345105). One run of each. The piles of 0126 were not
  measured again.
- The mark and its read are trusted bodies. `keep_round` has a proved contract, at most
  four rounds and none without its argument; the loop that calls it is ordinary Rust.

## What would change it
A measured cost of the store in `pthread_setspecific`, or another way to see that a
handler set a value in a slot that the round has passed.
