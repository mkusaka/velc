# 0068: Check the wider comparison wrappers separately

**2026-12-31 · Adopted**

Use Kani 0.69 on the shipped Rust bodies with memory and initialization
checks enabled. Replace only each digest-bound assembly callee in the
private staged build. Neither the Kani model nor its symbolic inputs
establish a processor's instruction behavior or its capability level.

| Body | Fixture domain and checked result | Unwind |
|---|---|---:|
| `odd16` on AArch64 | Two initialized 18-byte arrays; same allocation or disjoint, offsets 0–2, every nibble in the 16-byte window. A nibble is nonzero exactly for a pre-call mismatch. | 17 |
| `read_mask64` on AArch64 | Two initialized 66-byte arrays; same allocation or disjoint, offsets 0–2, all `u8` ISA arguments, every mask bit. | 65 |
| `zmm_mask` on x86-64 | Same 66-byte arrays, offsets, alias cases and bits, assuming AVX-512F/BW for the model. | 65 |
| `equal_group` on both targets | Two initialized 130-byte arrays; same allocation or disjoint, offsets 0–2, every byte of the 128-byte comparison. ISA 0 on AArch64, levels 0–2 symbolically on x86-64. Check equality only when the result is true, as the contract says. | 9 |

All fixtures compare against independent pre-call arrays. A symbolic
index checks that every byte in both arrays is unchanged. Controls
flip a low bit, negate the equality result, or clobber an input byte
before calling the model. Each must fail its named assertion, not
an unwind or memory check. The models' finite loads and mask operations
do not justify additional function or loop contracts.

The native fixture compares the original instructions to each model
over every byte pair in each single lane, all other lanes equal. It
also checks that both inputs stay unchanged. It rejects a flipped
model bit or boolean and reports unavailable x86 ISA checks as skipped.
It covers neither arbitrary joint vectors nor every CPU. Unlike the
single-pass Kani model of group equality, native x86-64 runs each
available SSE2, AVX2 and AVX-512 branch independently.

Trial 52867421080 passed the native checks and rejected every native
mutant on both runners, including AVX-512. The Kani job reported success
but reused one artifact name for its wide harnesses; the rerun 52868394621
with a receipt for each harness passed and gives the Kani credit. Four-worker
suite times were 104 s AArch64 and 47 s x86-64, with below one second for
each native sweep. Dispatch `mem-wide`, keeping the core push gate.
Local replay: `python3 verification/bounded/trusted/check.py --suite
mem-wide` with the pinned Kani and vstd workflow inputs.
