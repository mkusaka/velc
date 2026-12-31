# 0044: Check stdio's buffer and raw-copy assumptions separately

**2026-12-31 · Adopted**

Execute the shipped bodies for the observable value and frame clauses in
`buffer.rs` and `sink.rs`, and one property of the address that
`arguments::error_text` returns: it is not null and the byte there does not
wrap the address space. That it is the string for the number is not checked.
Only errno storage and the foreign `strerror` result are modeled.

The five byte operations use four initialized bytes per object, every byte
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
resolver and was not adopted here; [0051](0051-kani-stream-refuse.md) repaired it
and added it to the suite. Run this bounded sweep from the
[workflow](../../.github/workflows/trusted.yml) by hand with the choice `stdio`,
or by a push to a branch that begins with `work/pv-kani-` and ends in `-stdio`;
a run that starts otherwise takes the core suite unless the name of the
branch or the choice selects another one.
Locally: `python3 verification/bounded/trusted/check.py --suite stdio` with the
paths `--kani`, `--vstd` and `--out`.
