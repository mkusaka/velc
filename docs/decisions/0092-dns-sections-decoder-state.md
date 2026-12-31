# 0092: Prove DNS section traversal and the resumed decoder payload

**2026-12-31 · Adopted**

Keep the routine job unchanged; add elective Aeneas/Lean checks of two
more properties over the shipped Rust. The source exporter, pinned
Charon/Aeneas and Lean remain proof tools, not release inputs.

- `dns-sections`: independently specify a sequence of questions or resource
  records from musl 1.2.6 `ns_skiprr` and the field layout in RFC 1035. Compose
  the existing `dn_skipname` grammar with the type/class header and, for a
  resource record, TTL, big-endian RDLENGTH and that many payload bytes.
  `wire_records::skip` terminates and returns exactly the grammar's endpoint,
  or `None` iff there is no such endpoint. This covers all byte slices, Rust
  cursors and `u32` counts with no unrolling limit. Count zero returns the
  input cursor, even past the end. It does not follow name pointers, validate
  RDATA, prove `ns_initparse` or `ns_parserr`, or model raw C memory or errno.
- `mb-resume`: C11 §7.29.6.3.2 permits resumption from conversion state.
  For UTF-8, musl 1.2.6 carries an accumulated prefix across calls. Velc's
  private representation stores its payload in 15 bits. Prove that saving and
  restoring preserves the payload whenever it fits in those bits, for every
  value of the other fields. This is a theorem on `unpack` after `pack`, not
  equality of the opaque state bytes with musl. It does not prove that every
  caller supplies such a prefix, that the length and class round-trip, or that
  the complete decoder is equivalent.

For DNS the comparison includes `wire_names::{octets, skip}`,
`wire::decode16` and `wire_records::{get16, advance, header_len, record_start,
next_record, skip}`. The proof harness reproduces the `mod` and `use`
bindings by hand; review checks them against the shipped modules, not the
source comparison. The pinned pretty-printer misaligns two branches;
the driver changes only their layout and checks the
non-whitespace tokens. For the decoder the comparison includes `Pending`,
`tag`, `length_tag`, `pack` and `unpack`. Neither scope introduces a stub for a
shipped routine. Both proofs use only Lean's standard axioms.

Wrong shipped-text variants are rejected by source comparison and Lean:
radix 255 for the network word, a question advancing only past its name,
and dropping payload bit 14 separately when saving and when restoring.
The DNS relation provides an independent check of both acceptance and
rejection, and the decoder states one composition rather than a claim
about the marker alone. Neither exposed a shipped behavior difference.

Initial DNS trials failed to close slice-read and loop obligations
(52913478228, 52914633533, 52915958631). Initial decoder trials did not
close the unpacking proof; `bv_decide` also introduced native axioms that
would not pass the audit (52913756059, 52914643254, 52916029893). Those are
not semantic controls. The accepted runs 52916795330 and 52916805489 took
about 180 s and 150 s respectively for the extensions, including setup and
controls. Run these by hand or on reader-stage branches; keep the sum of
cold extensions off routine CI.
