# Check complex-number bit encodings independently

Verus already verifies these helpers. Run the same Rust bodies under
Kani with memory and initialization checks, using integer operands only.
No Kani or test credit is claimed for floating arithmetic, processor
status, transport of NaNs in registers or an untested part of a wrapper.

| Body | Exact domain and check | Wrong version |
|---|---|---|
| `project80` | All pairs of u64 significands and u16 exponent/sign words. Check the special infinity projection and the sign taken from the imaginary part | Take the sign of the real part instead |
| `project32`, `project64` | All pairs of u32 or u64 encodings respectively. If either is infinite, project to infinity and a signed zero; otherwise preserve both words | Return a positive zero regardless of the sign |
| `flip32`, `flip64` | All u32 and u64 encodings. Keep the payload and complement only the sign | Also flip the lowest payload bit |

The executable predicates bind the literal Verus clauses and use only
by-value inputs. No loop or size limit needs a Kani function or loop
contract; no harness sets an explicit unwind. The earlier combined
trial 52856678722 passed all 13 AArch64 and 10 x86-64 pairs, including
these five (45 s and 23 s overall on four workers).

Replay via `float-bits` dispatch, or `python3
verification/bounded/trusted/check.py --suite float-bits` with the pinned
Kani/vstd inputs. These already-proved bodies get no new trust rows.
