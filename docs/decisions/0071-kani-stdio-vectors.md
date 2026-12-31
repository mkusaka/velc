# 0071: Check stdio byte and vector forwarding

**2026-12-31 · Adopted**

Run the shipped stdio wrappers with memory and initialization checks on.
Model only the foreign I/O calls. The fixtures have two disjoint initialized
four-byte objects and independent pre-call snapshots. Offsets and lengths
cover all fitting windows, including empty ones and one-past empty pointers.
Every i32 descriptor and modeled reply from -1 through the requested byte
count is included. No real kernel call, errno, descriptor lifetime or
concurrent stream use is established.

| Body | Check and wrong version |
|---|---|
| `kernel_read` | One pointer/length and descriptor, returned count, delivered prefix and unchanged remaining bytes. Shorten the request by one. |
| `kernel_readv` | Two ordered pointer/length pairs and descriptor. Return and deliver the symbolic payload into the first window and then the second; check every byte and both frames. Pass only the first vector. |
| `kernel_writev` | Two vectors or just the second (`n == 0`), appropriate ordered bytes from pre-call snapshots, descriptor and model result. Both input objects remain unchanged. Always pass both vectors. |
| `Stream::line_byte` | One borrowed stream at any i32 descriptor, either unset line mode or line buffering with one byte of capacity. Return -1 or newline respectively. Flip a low bit. |

Vector fixtures set unwind 10; the line-mode fixture has no explicit
unwind limit. `kernel_writev` and `line_byte` have no Verus ensures:
these are effect checks. The read-side byte assertions instantiate the
modeled payload, not the erased `Ghost<Seq<u8>>`. The test-only C stubs
make no claim about which actual kernel replies or bytes will occur.
Changing the width of the current fixtures would need new measured
bounds; function/loop contracts do not remove their memory domains.

Use `python3 verification/bounded/trusted/check.py --suite stdio` with
pinned Kani and vstd or the existing stdio workflow dispatch. There is
no new push trigger or shipped object change.
