# 0067: Check comparison wrappers against pre-call bytes

**2026-12-31 · Adopted**

The earlier SIMD and scalar fixtures compared the results to the live
inputs after the call. Snapshot both input arrays and require both
arrays to be unchanged. A wrong wrapper that changes its selected
byte before calling the raw routine must fail the named assertion.
Keep the original flipped-model and swapped-mask controls as well.

| Body | Exact fixture domain | Projection |
|---|---|---|
| `observed` | Initialized three-byte arrays, every offset and either side, same or disjoint allocations | Returned byte from the snapshot |
| `odd2`, `odd4`, `odd8` | Initialized arrays of 4, 6, 10 bytes, offsets 0–2 and every lane, same or disjoint allocations | Snapshot byte equality iff the XOR lane is zero |
| `odd16`, `ymm_masks` (x86-64) | Initialized arrays of 18/66 bytes, offsets 0–2 and every bit, same or disjoint allocations; unwind 17/33 | Mask equals the per-lane comparison of the snapshots |
| `remembered` (x86-64) | One thread, available ISA levels 0 to a symbolic maximum 0–2; cache initially 255 or any supported level | Return the sentinel or a supported level; wrong version flips bit 2 |
| `remember` (x86-64) | One thread, cache initially 255, every level supported by that model | Store the level; wrong version omits the store |

The other fixtures have no explicit unwind limits. The cache model
uses an ISA prefix because AVX-512 also requires AVX2. It does not check
CPUID/XCR0 or visibility to another thread. `remember` has requires but
no ensures; the assertion is labeled an effect.

Kani 0.69 rejects inline assembly before applying stubs. It runs the
shipped wrappers with digest-bound raw callees in a private staged copy.
The `core/one_byte` and `core/odd2_4_8` receipts independently test scalar
hardware. The native x86 mask fixture checks every single-lane byte pair
and the input frame of both the instructions and model; a source-writing
model is refused independently of a flipped mask. Joint vectors and the
AVX2-unavailable hardware path have no new native coverage.

Trial 52858738091 rejected the byte-load mutant at compilation, not its
assertion. Trial 52861686981 passed the corrected scalar/cache suite but
predated snapshots. Run 52864184375 passed with scalar snapshots and
clobber controls. Whole-array equality in the SIMD fixture exceeded
Kani's `memcmp` unwind limit (52864185089). Check an independent symbolic
index over every frame byte instead; the quantified property and memory
checks are unchanged. Native comparison and both native controls passed
in that run. Replay core for masks; dispatch `mem-scalar` for scalar/cache. Local command: `python3
verification/bounded/trusted/check.py --suite mem-scalar` with the pinned
inputs from `.github/workflows/trusted.yml`. Both memory checks stay on.
