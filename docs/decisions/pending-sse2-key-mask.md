# Prove the SSE2 string mask's borrowed input

**2027-01-01 · Trial**

The string scanner now proves the aligned load address and supplies the
byte permissions and values for the visible lanes. I16 and V4 describe the
one SSE2 load and the key/zero mask. There is no proposition about the
value of any other lane. AArch64 keeps its existing quiet-mask boundary.

Keep one SSE2 instruction template. The checked string leaf uses its
actual byte loans; the legacy byte-range adapter continues to use the
same template through its existing abstract memory contract. Neither
path manufactures a loan for the other. The x86-64 trial verified the
core and matched all three core profile objects (53202736800).

The existing scalar Kani projection still replaces the legacy `key_mask`
call; its source gate now pins both that wrapper and the exact shared
instruction template. The Verus control shifts the actual load operand
out of alignment. The native control changes the shared mask operation.

The proof map changes nine x86-64 safety rows only: `strlen`, `strnlen`,
`strchr`, `strchrnul`, `index`, `strrchr`, `rindex`, `strcspn` and `strpbrk`.
