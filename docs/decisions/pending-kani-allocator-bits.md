# Cross-check allocator routing and recycle arithmetic

These verified helpers operate on by-value integer operands. Run their
shipped Rust bodies with memory and initialization checks, and bind the
Verus clauses and named class and recycle tables. This sweep checks
arithmetic, not live mappings, ledger rights or concurrent publication.

| Body | Exact domain and result | Wrong version |
|---|---|---|
| `route` | All `usize` requests; smallest fitting class through 4096, or no pooled class | Route a 4096-byte request one class lower |
| `bank_index` | Counts 32 and 128, every `hot` and `step` below the count; modular index in range | Miss an exact wrap |
| `hint_word` | All `usize` previous words and every bank under 128; pack bank and preserve the contention flag | Lose the flag if the previous word is above 128 |
| `recycle_depth` | All five recycle classes; exact depth in 4–64 | Set class 2 to depth 4 |
| `recycle_index` | All lanes 0–7, depths 4–64 and steps below depth; correct rotation and in-range result | Omit the first-group rotation at depth 8 |
| `recycle_slot` | All `usize` lengths; exact result from the five recognized sizes | Route 69,632 to the wrong slot |
| `recycle_publish` | All triples of `usize` addresses and lengths; require an exact non-wrapping 32-byte offset and a recognized length | Use a 31-byte offset |

The last two checks set unwind 6 for the independent five-element
fixture search; the other checks set no explicit unwind. The production
paths are loop-free. Function contracts would add no new operand range,
and abstracting the fixture loop would not add coverage.

The earlier combined trial 52856678722 passed the first three pairs on
both CPUs. Replay the dedicated sweep using manual `alloc-bits` or
`python3 verification/bounded/trusted/check.py --suite alloc-bits` with
pinned inputs. No push gate or published verdict changes.
