# 0072: Check four output sink bridges

**2026-12-31 · Adopted**

Call the shipped Rust bodies with Kani memory and initialization checks.
Assert only their executable effects. `whole` has an explicit Verus
contract about erased rights, matched for drift; the concrete pointer
and frame test is not a proof of those rights. The others have no
`requires` or `ensures`.

| Body | Exact scope | Wrong wrapper |
|---|---|---|
| `whole` | Every subwindow of an initialized `[u32; 4]`, including empty and one-past-end; same pointer and unchanged bytes, sampled by a symbolic index | Shift the returned pointer or swap two elements in place |
| `broken` | A fresh local stream, any i32 fd, pristine or marked failed with any i32 errno | Invert the flag |
| `started` | A fresh local stream, any i32 fd, with buffer inactive or explicitly started for writing | Invert the flag |
| `last_error` | Any i32 from a fresh local errno slot | Flip one bit |

No explicit unwind override. The stream flag setters do not perform I/O.
The `broken` setup and `last_error` use a local C errno slot in place of
TLS lookup. No claim about TLS, concurrent access, permission transfer,
wide codecs, or calling code outside these fixtures. No loop or function
contract would extend the bound of these single-call effects.

Replay the `stdio` workflow dispatch or use `--suite stdio` with the
pinned tools and `verification/bounded/trusted/check.py`.
