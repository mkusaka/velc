# 0084: Check six executable lock projections on the current word contracts

**2026-12-31 · Adopted**

Keep initialization and memory checks. Run both shipped macro instances
using a fresh atomic word and every signed or unsigned 32-bit value.
Exchange and swap receive all Rust success orders with Relaxed failure.
`recalled` uses its shipped Acquire load. No stubs or explicit unwind limit.

| Body | One-thread check | Wrong body |
|---|---|---|
| `exchange` | Success requires a match and stores the replacement; failure preserves the word and returns a value unlike the expected one. Neither the payload of `Ok` nor that the returned value is the one of the word is checked, as the contract states neither | Flip the replacement's low bit |
| `exchange_weak` | Success has the same store; failure may be spurious and preserves the word | Flip the replacement's low bit |
| `swap` | Exact old and replacement words | Flip the replacement's low bit |
| `recalled` | Return and preserve the only word in this history | Flip the low bit of the returned value |
| `Locked::new` | Every even u8 in an executable `Rule` instance; exact state and an initially free lock | Substitute zero for the state |
| `vm::words` | Two initialized global words with any u32 values; check exact reference positions and unchanged contents | Reverse the references |

Keep the current optional signed transfer clauses in the text check. The
fixture supplies erased tracking tokens; neither it nor the word fixtures
check receipts, concurrent ordering, ghost ownership or native futexes.
`vm::words` checks a concrete effect, not its ghost-state relationship.
The prior word-only fixture passed 52878515576 on the older contracts;
52874994061 failed to select its harness before that fix. Run 52880175362
also rejected the first `Locked::new` mutant because it would drop `T`
in a const function. The replacement consumes the staged `Even` input
without dropping it so the mutant can fail at the value assertion.

Replay the `owners` Kani workflow dispatch, or use
`verification/bounded/trusted/check.py --suite owners` with pinned tools.
The new Kani executions belong to `owners` only. The text comparison runs
before the choice of the suite, so the core push gate also checks the new
contract texts, helper digests and fixtures. No verdict class changes.
