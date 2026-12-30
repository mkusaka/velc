# Check scalar comparison wrappers and the processor cache

Use the shipped Rust wrappers on both CPUs. Kani 0.69 rejects inline
assembly before a stub can be applied, so replace only the staged raw
byte and XOR-load callees, bound to their complete source digests. The
native `core/one_byte` and `core/odd2_4_8` tests are separate hardware
evidence; the Kani run does not execute or prove the assembly.

| Body | Exact domain | Checked projection and wrong version |
|---|---|---|
| `observed` | Initialized three-byte arrays, every offset and either side, same or disjoint allocations | Returned byte; flip bit 0 in the callee model |
| `odd2`, `odd4`, `odd8` | Initialized arrays of respectively 4, 6, 10 bytes, offsets 0–2 and every lane, same or disjoint allocations | Per-lane equality iff the XOR lane is zero; flip bit 0 in that callee model |
| `remembered` (x86-64) | One thread, modeled available ISA levels 0 through a symbolic maximum 0–2, initial cache 255 or any supported level | Value is either sentinel or supported; flip bit 2 |
| `remember` (x86-64) | One thread, cache initially 255, every level supported by that same model | Store changes cache to the level; omit the store |

The cache model uses a prefix of ISA levels: the AVX-512 predicate
requires AVX2, and baseline SSE2 needs no probe. The fixture does not
check CPUID/XCR0 or visibility to other threads. `remember` has only
requires; its generated assertion is an effect, not a Verus ensures.
The memory and uninitialized-read checks remain enabled; no fixture
uses a loop or sets an explicit unwind limit.

The initial scalar sweep (52858738091) passed the cache and XOR pairs.
The wrong byte model did not compile: the flip was outside the unsafe
expression. Put the flip inside and rerun; a compile failure is not
credit. Host checks bind both architectures' exact assembly and
reject a changed byte or word fragment. Replay with `--suite mem-scalar`
and the pinned Kani and vstd arguments from `.github/workflows/trusted.yml`.
