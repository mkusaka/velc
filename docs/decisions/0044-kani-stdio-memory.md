# 0044: Check stdio's buffer and raw-copy assumptions separately

**2026-12-31 · Adopted**

Execute the shipped bodies for the observable value and frame clauses in
`buffer.rs` and `sink.rs`, and the returned address in `arguments::error_text`.
Only errno storage and the foreign `strerror` result are modeled.

The byte operations use four initialized bytes per object, every byte
symbolic, all fitting offsets and lengths 0–4, and every target byte.
`copy` uses disjoint objects. `copy_within` checks all fitting windows in one
object, including overlap, against a before-image. `lent` checks content and
length. `set_bytes` also checks the untouched tail beyond the `k+n` in its
ensures. The unwind limit is 6. `error_text` has no explicit unwind limit;
its fixture selects one of two live static C strings for every i32 errno.

Controls shorten each copy and slice, alter a zero or fill byte, or return
null from `error_text`. Each must fail only its projected ensures. Ghost
rights, kernel actions and the real errno and strerror are not checked.

Run 52855176627 passed these six bodies and their controls on both CPUs.
Its separate `reads::Stream::refuse` check failed in the tool's stub
resolver; that check is not part of this suite. Run this bounded sweep by
hand with `--suite stdio` or on a work ref ending in `-stdio`.
