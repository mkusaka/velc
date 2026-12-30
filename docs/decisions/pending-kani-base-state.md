# Check ranked single-thread memory effects

`errno::load` and `Settled::get` are among the first executable leaves
in the proven-entry name ranking. Test them and the adjacent writes
without assuming native TLS or a concurrent memory model:

| Body | Domain | Checked effect and wrong version |
|---|---|---|
| `errno::load` | One aligned initialized stack i32, every bit pattern | Reads the initial value; flip bit 0 |
| `errno::store` | One aligned initialized stack i32, every initial and written value | Leaves the provided value; flip bit 0 |
| `Settled::new` | One u32, every initial value | Cell starts with the value; initialize with zero instead |
| `Settled::get` | One initialized `Settled<u32>`, every initial value | Returns the current value; return zero instead |
| `Settled::set` | One `Settled<u32>` and a live `Alone` token in one thread, every initial and written value | Cell holds the provided value; omit the store |

None of these leaves has a Verus ensures. The clause check guards the
unchanged requires or absence of clauses; the executable assertions are
labeled effects, not ensures. The harnesses have no explicit unwind
limit and keep memory and initialization checks enabled. The i32 pointer
is to a fixture slot, not a claim about kernel or runtime TLS; no
interleavings, multiple `Alone` tokens, or other types are checked.

The higher-ranked `caller::show` and `auxv::pairs` discard the runtime
inputs and return only erased rights. `auxv::slots` does the same.
Keep reading evidence for those bodies: mutating the claimed address or
rights has no executable effect for Kani to observe. `auxv::read_pair`
already has a direct core check and an uninitialized-read control.

Replay `verification/bounded/trusted/check.py --suite base-state` with
the pinned Kani and vstd arguments in `.github/workflows/trusted.yml`.
