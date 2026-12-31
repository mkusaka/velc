# Take the lock of the keys at the end of a thread only for a value

Date: 2026-12-31. State: adopted.

## What failed

One run of `tests/aarch64/gaps/forks.c` on AArch64 (run 52959639097) printed
`all: hung 0 failed 2 enough 1` where musl has `failed 0`; a repeat passed. The
test did not say what had failed. It now prints the errno of a fork, or the signal,
the exit status and the subject of the child, on lines that only a failure has.

## What was found

With all thirteen subjects busy on two processors, the test on velc grew to more
than 40000 threads within three minutes; musl beside it stayed below 20. In samples
of 400 threads every one slept on the lock of the key table (`STATE` in
`crates/velc-thread/src/keys.rs`). With that many threads `fork` returned -1 with
EAGAIN, in musl's processes too, because the limit is shared; clone and mmap failed
as well. The run of 52959639097 kept no errno, so that its two failures were EAGAIN
is inferred from this, not read from it.

At its end a thread went through the 128 keys and took the lock for each, also if it
had never set a value. While one thread creates and deletes keys, the end of a thread
therefore waited up to 128 times for a lock that the busy thread takes again at once.
`aio_read` starts a detached thread for each request and does not wait for its end,
so the threads that were ending piled up.

musl 1.2.6 (`__pthread_tsd_run_dtors`) looks at `tsd_used` first and takes no lock
for a thread without values; otherwise it takes a read lock once in a round and again
after each destructor.

## Decision

`take` reads the slot first and takes the lock only if there is a value. Only the
thread itself and its signal handlers put values into its slots; another thread can
only make one null, in `pthread_key_delete`. So an empty slot has nothing for a
destructor, and a slot with a value is read again under the lock, as before. A flag
like `tsd_used` would need a word in the thread record and a store in each
`pthread_setspecific`; the 128 loads at the end of a thread are cheaper to keep right.

With the change the same test has at most 16 threads.

## Tests and proofs

- `leaving` in `tests/aarch64/threads/keys.c` starts detached threads while two
  others create and delete keys. Without the change 3000 threads were there at once in
  five of five runs, after about 3050 creations; with it, and in musl, never.
- `take` is verified as before and needs no new assumption: the early return calls
  `Place::value`, whose trust is recorded. The verifier says nothing about how often
  a lock is taken, so only the test finds the old version wrong.
- No assumption about forks was wrong. C9 (a closed lock is opened once) and C5 (nobody
  has a lock in the child) in `docs/assumptions.md` were kept: no child died and no
  gate was at fault. The fork failed before there was a child.

## What would change it

A thread with values still takes the lock once for each value and round, musl once in
a round. If many values and busy keys pile threads up, take it once in a round here too.
