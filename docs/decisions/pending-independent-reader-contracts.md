# Independent contracts for foreign-data readers

Context: the shipped readers already have Verus contracts. We checked original
Rust bodies against separately derived rules before trying broader parser proofs.
The executable-source comparison erases proof syntax only. The new independent
provers, models, and annotations are not used by release builds. The existing
Verus build and its rustc object checks are unchanged.

| Scope | Experiment and evidence | Refused control |
| --- | --- | --- |
| DNS fields | `dns-windows`, 52860453648, 38.614 s: exact field extents. `dns-fields`, 52863270794, 534.447 s: exact 16/32-bit fields and fixed header order | Strict right boundary, displaced end, swapped fields and a short header |
| DNS traversal | `dns-traversal`, 52869965849, 441.864 s: empty-count identity and at least 5/11 bytes consumed per question/resource record on success | Return the initial cursor after traversing records |
| Regex | `regex-digit`, 52863907761, 42.077 s: decimal repeat digit or rejection above 255, from `regcomp.c` and `limits.h` | Reject the exact limit, or shift the decoded digit |
| Formats | `formats`, 52866027603, 49.033 s: first NUL or `%` in a readable printf format, and saturated wide scanf width-digit step | Ignore `%` in the literal loop; move the scanf saturation threshold |
| Decimal exponent | `exponent`, 52866376993, 58.610 s: first nondigit and exactly the capped magnitude, after any exponent sign | Return the magnitude plus one |
| Other readers | `readers`, 52866377429, 83.640 s: first bracket subexpression closer, TZ peek/skip, TZif transition type byte, and catalogue header/table extents | Wrong closing byte, stalled TZ cursor, wrong TZif byte value, and a catalogue table that rejects an exact fit |
| Catalogue search | `catalogue`, 52868826348, 101.266 s: returned keys and complete record extents; first NUL, or no available NUL | Accept wrong key; report the wrong terminator index |

These are deductive Prusti checks over all admitted values, not enumerations
or random tests. They agree with the corresponding Verus clauses. The
catalogue NUL proof additionally states completeness when no NUL is found.
Oversized
scanf widths and strtod's exponent cap are velc policies, not promises from
C or POSIX and not claims about the result of signed overflow in musl.
The DNS field and exponent checks trust a functional contract for immutable
Rust `slice.get(usize)`; the printf proof substitutes a checked slice for
`Text::look` (`crates/velc-base/src/caller.rs:602`). None of the checks
establish validity of foreign pointers or cover C ABI.

Decision: run the Prusti leaves and repeat-digit check routinely. Run the
other scopes manually, with the decoder run automatic on its stage branch.
The reviewed sweep (52867288024) took 14m12s beyond the routine 86 s. Aeneas/Lean provides a separate kernel for translated functions
and loops; prefer it where a compositional result or a completeness proof is
difficult to express in Prusti. Candidate tools refused and why are recorded
in `independent-rust-provers.md`. Reconsider the split if field-verification
cost drops below the routine budget, or if native slice support removes the
need for the explicit model. Actions 52867780896 (180.947 s) checked
`wire_names::skip` with `bash verification/second/prove-marker.sh dns-name`:
termination and a strict forward in-message endpoint, with only standard
Lean axioms. Controls rejected an endpoint that did not advance on NUL,
a specification requiring two bytes, and changed executable text. Before
checking `wire_records::skip`, the traversal suite discharges its imported
name endpoint contract against these exact bytes. Do not infer message or
format acceptance from an extent, cursor, or arithmetic proof.

Proof guide: run `bash verification/second/prove-mb.sh <scope>` with the scope
from the table, on the x86-64 CI runner. Check the intended negative diagnostic
and source comparison as well as the good case. These checks do not verify
record traversal, full conversions, regex interval grammar, the full fnmatch
engine, TZ/TZif layout validation, or key-search completeness for catalogues.
