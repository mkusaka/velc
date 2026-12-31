# Check the signed and unsigned atomic word wrappers

Run the two shipped instantiations of `word!` on fresh atomic words in
one thread. The input includes every signed or unsigned 32-bit value;
the fixture compares signed values through their exact u32 bit patterns.
Exchange and swap accept every Rust success order with Relaxed as the
failure order. `recalled` uses the shipped Acquire load. Memory and
initialization checks stay on; no models or explicit unwind limits.

| Macro body | Checked projection | Wrong version |
|---|---|---|
| `exchange` | Success requires a match and stores the new word; failure reports a value different from the expected operand and preserves the word | Flip the low bit of the new operand |
| `exchange_weak` | Same successful effect; a failure may be spurious but preserves the word | Flip the low bit of the new operand |
| `swap` | Return the exact old value and store the new one | Flip the low bit of the new operand |
| `recalled` | In this one-write history, return and preserve the initial value | Flip the low bit of the loaded result |

The Verus clauses and named history helpers are pinned by the check.
These single-thread projections do not establish history membership in
larger executions, how spurious failures arise, permissions or ordering.
The fixture uses only scalar pre-call expectations. There are no loops or
expensive callees to justify function or loop contracts here.

The first owners run, 52874994061, found none of the four harnesses
because the runner used the re-exported module instead of the definition
path `sleeping::proof::word`. That selection failure is not control evidence.
Replay `python3 verification/bounded/trusted/check.py --suite owners`
with the pinned workflow inputs. No core push gate or verdict changes.
