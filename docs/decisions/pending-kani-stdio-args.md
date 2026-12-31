# Audit six stdio argument cursor effects

Kani calls the shipped `Args` wrappers and their shipped Rust callees
without an ABI model replacing any body. The fixture builds a cursor from
live storage and the AAPCS64/SysV offsets, not an actual C variadic call.
Check result bits and fields of the cursor against independent pre-call
values. These wrappers have no `requires`/`ensures`; the assertions describe
bounded effects, not verification of argument types, alignment or ownership
at the C boundary.

| Body | Tested value and wrong wrapper |
|---|---|
| `Args::int` | Low 32 bits of any word; flip a bit after reading. |
| `Args::word` | Any u64 word; flip a bit. |
| `Args::pointer` | Null or a live byte, with separate addresses for stack and save area; replace with null. |
| `Args::double_bits` | Any u64 encoding; flip a bit. |
| `Args::long_double_bits` | Any binary80 payload (low 80 bits) or binary128 encoding; flip an exponent bit. |
| `Args::again` | Copy all fields of the original cursor without advancing it; advance the copy once. |

One call per check with every valid initial GP (0–6 on x86-64, 0–8 on
AArch64) and vector (0–8 on both) slot, inclusive of the exhausted slot.
The 16-byte-aligned stack has four initialized eight-byte cells and the
initial pointer is at offset 0 or 8. Long double takes an aligned stack
quadword on x86-64; AArch64 uses a vector slot when available. No invalid
cursor, allocation frame assertion, uninitialized ABI padding, assembly
entry, C promotion, or arbitrary external pointer is covered. No explicit
unwind override or loop summary is used. The existing argument_list property
test exercises sequences of up to 24 arguments separately.

Replay `stdio-args` on the trusted-leaf workflow or use the same suite in
`verification/bounded/trusted/check.py` with the pinned Kani and vstd.
The push gate and the existing stdio dispatch are unchanged.
