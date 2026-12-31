# 0121: Take the lock of the keys at the end of a thread only for a value

**2026-12-31 · Adopted**

## What failed
One run of `tests/aarch64/gaps/forks.c` on AArch64 (run 52959639097) printed
`all: hung 0 failed 2 enough 1` where musl has `failed 0`; a repeat passed. The
test did not say what had failed. It now prints the errno of a fork, or the signal,
exit status and subject of the child, on lines that only a failure has.

## What was found

With all thirteen subjects busy on two processors, the test on velc grew to more than
40000 threads within three minutes in a local Arm container; musl beside it stayed
below 20. In samples of 400 threads every one slept on the lock of the key table
(`STATE` in `crates/velc-thread/src/keys.rs`). There `fork` returned -1 with EAGAIN,
in musl's processes too, because they share the limit. The Arm runner allows its
service 6327 tasks. In two loops with the old code (52970817946, 52977348489) the
runner was lost. In a scope of 6000 tasks (52981482192) all 19 runs of velc passed 100
threads and one reached 6000 and its alarm; musl had at most 29. The run of
52959639097 kept no errno, so EAGAIN is inferred for its two failures, not read.

At its end a thread went through the 128 keys and took the lock for each, also if it
had never set a value. While one thread creates and deletes keys, the end of a thread
therefore waited up to 128 times for a lock that the busy thread takes again at once.
`aio_read` starts a detached thread for each request and does not wait for its end, so
they piled up.

musl 1.2.6 (`__pthread_tsd_run_dtors`) looks at `tsd_used` first and takes no lock
for a thread without values; otherwise it takes a read lock once in a round and again
after each destructor.

## Decision

`take` reads the slot first and takes the lock only if there is a value. Only the
thread itself and its signal handlers put values into its slots; another thread can
only make one null, in `pthread_key_delete`. So an empty slot has nothing for a
destructor, and a slot with a value is read again under the lock, as before. A flag
like `tsd_used` would need a word in the thread record and a store in each
`pthread_setspecific`. ([A later change](pending-thread-end-rounds-by-mark.md) added it.)

With the change velc had at most 22 threads and musl 34, in 67 runs of each without a
failure (52977393117).

## Tests and proofs

- No test of the suite refuses the old version. A trial started detached threads while
  two others created and deleted keys, and failed at 3000 threads. The old version
  reached that in most settings, but so did the new one on one processor (5 of 5)
  or beside busy processes, and musl in 4 of 10 runs on one busy processor. There
  the threads sleep on the lock of the thread list, which `pthread_key_delete` and
  each end of a thread take, as in musl. Three other measures failed too.
- `take` is verified as before and needs no new assumption: the early return calls
  `Place::value`, whose trust is recorded. The verifier says nothing about how often
  a lock is taken.
- C9 and C5 of `docs/assumptions.md` were neither wrong nor broken in what was seen:
  the fork failed before there was a child.

## What would change it

Both distances named here, the lock for each value and more threads that wait for the
list on a busy machine, are gone with
[a wakeup at each release](0126-thread-end-wakeups.md), which replaces `take`.
