# 0074: Independent Lean contracts for DNS names, TZif words, and decimal steps

**2026-12-31 · Adopted**

Keep the routine check unchanged. On demand, translate selected shipped Rust
with the pinned Charon and Aeneas releases and prove the resulting Lean terms
against independently written contracts. Extraction alone is not a proof.
The second prover, contracts, and models are not release inputs.

| Scope | Independent contract | Control |
| --- | --- | --- |
| `dns-exact` | musl 1.2.6 `dn_skipname`: an encoding is a root octet, a complete two-octet pointer, or a label followed by an encoding. Prove termination and that exactly the grammar's endpoint is returned, for all slices and cursors. | Treat 192 as a label. |
| `tzif-lean` | TZif stores four- and eight-byte network-order words. Prove termination and the exact unsigned value for all in-bounds words of these widths. | Reject an all-ones word; use radix 255. |
| `decimal-steps` | musl 1.2.6 `decfloat` counts digits after the radix point and retains nonzero discarded information. Prove fraction counting, retained count increment below its limit, and discarded count and sticky flag updates. The local counter contracts use the explicit machine wrapping of the Rust bodies. | Replace sticky OR with AND. |

Each wrong body changes the comparison of executable Rust and makes the
semantic obligation fail. The successful theorems use Lean's standard axioms
only. These checks complement the Verus specifications; in particular, the
name grammar gives acceptance and rejection, not just an extent guarantee.
The grammar is musl's name-skip grammar, not RFC validation of labels or
expansion of pointers. No theorem here proves resource-record acceptance,
TZif layout or signed timestamps, or decimal scanning or rounding end to end.

Trial proof steps took 161 s, 163 s and 173 s respectively (Actions
52875442683, 52877285498, 52877676354). Other checks still required the existing
Prusti contracts. See [the proof guide](../proof-guide.md) for the separate
manual scopes. Revisit code that needs a mutable borrowing model when the
pinned translators and provers can check the original scanner with one.
