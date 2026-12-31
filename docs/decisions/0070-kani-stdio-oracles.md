# 0070: Snapshot stdio inputs and check two stream transitions

**2026-12-31 · Adopted**

`buffer::copy` and `buffer::lent` previously read the live input after
calling the body. Against a pre-call snapshot, check the copied or lent
bytes and that the source is unchanged. A staged body that flips the
first addressed byte before copying or lending it must fail the named
assertion; the existing short-copy/short-slice controls still run.
Retain the four-byte initialized arrays, all fitting windows including
empty ones, each output byte, and unwind 6. `copy_within` already uses a
before-image; zero and set_bytes already use independent expected values.
The address-only error_text and constant-return refuse checks do not
use a post-call input as an oracle.

`Stream::buffer` checks the projected capacity, read/write status, unread
count, pending count and room. The fixture has one borrowed stream, an
initialized eight-byte reserve plus capacity 0–4, inactive or writing,
and every byte for one put while writing. Snapshot the state before the
loan, on the loan and after the loan ends. A wrong body unbuffers it
on entry. Trial 52858902766 passed this pair on both CPUs. No claim about
all buffer contents, other modes, locking or ghost rights follows.

`Stream::start` checks a fresh unbuffered writable stream at each i32
descriptor: the result is true and the buffer enters writing mode. It
has no Verus ensures. Negating the return is the wrong body. This does
not cover a nonwritable stream, flags, orientation or a kernel write.
Both stream fixtures use the default unwind limit and no additional stub.

Replay `python3 verification/bounded/trusted/check.py --suite stdio`
with the pinned inputs from `.github/workflows/trusted.yml`.
