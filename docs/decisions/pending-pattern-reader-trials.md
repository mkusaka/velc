# Independent repeat-count and bracket-token trials

These elective trials reuse the pinned tools in
[0039](0039-independent-rust-provers.md). They do not change shipped Rust.

## Regular-expression repeat count

POSIX bound syntax and musl 1.2.6 `parse_dup_count`/`parse_dup` distinguish
an absent decimal prefix from zero, consume the maximal digit prefix when
it fits `RE_DUP_MAX` (255), and reject an oversized value. Musl first
returns the oversized prefix to `parse_dup`; the Velc helper returns
`BADBR` directly. This comparison does not cover delimiters, paired
bounds, BRE/ERE syntax, or the compiled expression.

The Prusti trial proved the computed count just before `Option::map`,
but did not relate the successful return value to it (52926119621,
52926713361). It is not a qualified proof. Aeneas extraction passed
(52926995422); early Lean trials left result and branch obligations open
(52928319386, 52929246754, 52930123677).

The Lean contract is over all immutable byte slices and `usize` cursors,
including cursors past the end. It specifies the optional integer and
exact cursor on success and `BADBR` on overflow. The recursion measure
is the remaining slice length. The export compares `count`, `accum`,
`byte_at`, and `BADBR`. Charon/Aeneas and the Lean model of Rust scalars
and core are trust inputs. The one local core adapter is `Option::copied`:
after shared-reference erasure it preserves the variant and value, as in
Rust core. The cap mutation (255 to 256) must fail both the comparison
and the accumulator's mathematical postcondition.

## Fnmatch inner bracket token

Musl 1.2.6 `pat_next` scans for the same marker before `]` in an inner
class, collating symbol, or equivalence expression. The byte-level trial
separates opener validity, first matching closer, and no-closer result.
Comparison to musl is for a NUL-delimited C-locale pattern; collation,
full bracket parsing and the matcher are not part of this contract.

Prusti discharged the index-arithmetic obligation after exposing the
valid Rust slice extent, but left a rejection clause open (52926227636,
52927005246). It refused proposed duplicate or specialized `PartialEq`
models (52928067772, 52928575628); those models were removed. 52929236524,
52930112029 and 52930667199 isolate the rejection edges and the marker
read without changing the shipped function. These are proof failures,
not evidence of a musl difference or a shipped defect.
