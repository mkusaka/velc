# Check stdio's buffer and raw-copy assumptions separately

## Context and trial

Start with the executable value and frame clauses in `buffer.rs` and
`sink.rs`, then the return of `reads::Stream::refuse` and the pointer
result of `arguments::error_text`. The wrappers execute unchanged; use
models only for errno storage and the external `strerror` result.

The byte operations use four initialized bytes per object with every byte
symbolic, all fitting offsets and lengths 0–4, and every target byte.
`buffer::copy` uses disjoint objects; `copy_within` exercises all fitting
source and destination windows in one object, including overlap, against
a before-image. `lent` checks content and length. `set_bytes` also checks
that the tail beyond `k+n` is unchanged, more than its Verus ensures.
The byte checks use an unwind limit of 6.
`refuse` uses one borrowed descriptor stream (no I/O), arbitrary i32
error and descriptor, and one modeled errno cell. `error_text` uses
arbitrary i32 errno and maps its sign to one of two live constant strings.
These two checks have no explicit unwind limit.

Shortened copies and slice, a changed zero byte and changed fill byte,
wrong return from `refuse`, and null from `error_text` are the controls.
Each must fail only its own projected ensures. The ghost rights, the
kernel and the real errno and strerror implementations are not checked.

## Decision and evidence

Start this as the `stdio` manual suite in the existing trusted-leaf job.
Keep the default job within five minutes; include more checks there only
with timings. Run 52855176627 passed six bodies and their controls on both
CPUs, but Kani's resolver rejected the relative errno stub path in `refuse`.
Run 52856678332 used the absolute crate path and passed all seven checks
and their named controls. The check took 87 s on AArch64 and 48 s on x86-64.
The model checks the return from `refuse`, not real thread-local errno.
