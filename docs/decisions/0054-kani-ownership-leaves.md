# 0054: Check executable ownership projections

**2026-12-31 · Adopted**

Keep the existing memory and uninitialized-read checks on. Run the
shipped Rust leaves, bind their full clauses and named spec helpers, and
assert these observable projections in a separate `owners` sweep:

| Function | Exact fixture domain | Checked projection |
|---|---|---|
| search `Test::store` | Two initialized four-byte arrays, width 0–4; room `4/width` (room 4 for width zero), every `used < room`, every fitting key window in either array | Base address, width, copied bytes from a pre-call snapshot, the rest of the destination and the disjoint array unchanged |
| search `field` | One aligned uninitialized `Hdata` | Address of first field; no uninitialized read |
| search `kept` | One initialized `Hdata`, null table, arbitrary other field | Address of first field |
| search `key` | Lengths 1–4 including final zero, arbitrary nonzero prefix, every index | Length and bytes from a pre-call snapshot including the terminator, and unchanged backing bytes |
| alloc `memory::copy`, `zero` | Initialized four-byte arrays, every fitting offset and length 0–4; disjoint for copy | In-window byte values, using a pre-call snapshot for copy; copy also preserves the source |
| lock `Locked::open`, `open_alone` | One thread, every even u8 as a fixture instance of the state invariant; fresh acquired key or uncontended unkeyed loan | Returned state is even |

`Test::store`, `key`, and alloc `copy` and `zero` use unwind 6. The
rest set no explicit unwind limit. Shortened copies, the other field's
address, skipped first key byte, nonzero fill and an odd lock state
are refused by their respective named assertions. Review of 52860413354
found that `copy`, `key` and the disjoint case of `Test::store` read live
sources in the oracle. Keep independent snapshots and reject a separate
source-clobber mutant for each. The key mutant preserves its terminator;
the other two flip a source bit before copying. The check must fail at
the named assertion, not a compile, unwind or memory error.
Ghost ownership, provenance, and concurrent order remain out of scope.

The full trial 52855176749 failed on `Test::matches` and
`Order::compare`: Kani 0.69 does not support initialization checking
across function-pointer calls. Exclude both from this sweep rather than
silence that check. The existing `search/array_elements` and
`avl/caller_order` property tests supply test-only evidence for their
concrete callbacks, not proof of the C caller's comparator obligations.
Revisit if Kani supports this case.

Trial 52856678615 passed all eight supported body/control pairs in
55 s on AArch64 and 38 s on x86-64 with four workers. Revised run
52862400337, including the three clobber controls, passed in 61 s and
36 s respectively. A push to a branch that begins with `work/pv-kani-` and
ends in `-owners` runs this suite; other pushes run core.
Use `python3 verification/bounded/trusted/check.py --suite owners` with
the pinned Kani and vstd arguments from `.github/workflows/trusted.yml`.
