# 0082: Preserve the native search test oracles

**2026-12-31 · Adopted**

Kani 0.69 cannot check initialization across the indirect calls in
`Test::matches`. Keep the existing native callback test rather than
replacing a real indirect call with a Kani stub. Snapshot the expected
callback answer before the call. In `table_key`, use the pre-call key
bytes including the zero and check preservation of the arenas. A returned
view of a clobbered key must not define its own expected bytes.

| Body | Native fixture | Wrong body |
|---|---|---|
| `Test::matches` | 20,000 draws with the existing admissible array extents and indices, and a concrete callback returning an i32 and recording its arguments | Invert the result's equality-to-zero check |
| `table::key` | 20,000 draws of a key of at most 300 bytes plus its terminator | Return an unrelated literal, or clobber a nonempty key while preserving its terminator |
| `table::zeroed` | 5,000 draws: slot counts 1–3,000 or very large ones expected to fail, with native `calloc` | Put a non-null key in the first allocated slot |
| `table::field` | 5,000 draws of a live aligned `Hdata`; check the address and frame together with the `kept` result | Return the address of `unused` instead of `tab` |

These are native property tests, not exhaustive searches or new Verus
verdicts. The staged controls must fail the corresponding check. No
library source changes. `reviewed.json` pins the changed Kani fixture and
driver, and `check.py` pins the new contract and helper texts.

The owners Kani suite also stages a local `calloc` for `zeroed`. It tries
counts 1–4, failure or success, and every index of a 16-byte-aligned
four-entry backing array. Check the last recorded request, `(count, 16)`, the
returned base or null, and both pointer fields against the pre-call
marker or zero; a symbolic index includes the unwritten tail. The
wrong wrapper passes width 8 and the wrong model leaves the last
requested entry unchanged. Unwind 6. No native allocation, ghost block
permission, or general capacity guarantee is inferred from the model.
