# 0030: Reject Vest for DNS parsing

**2026-12-26 · Refused**

**Context.** A verified parser library might reduce work on foreign data
if it can run with the pin and preserve musl's parse rules.

**Tried and found.** Vest 0.2.4 compiled without its proofs with the then
pinned Verus. A resource-record bounds example verified against that
library; full library verification did not finish within the trial limit.
No combinator was found for DNS references to earlier message positions.
The trial object called library code with panic edges.

**Good.** The combinators can express record bounds and support `no_std`
without default features.

**Bad.** A partial trial cannot qualify library proof and trust. DNS would
still need custom reference logic, and the dependency would add runtime
objects and unsupported panic paths.

**Decision.** Keep the direct checked DNS parser for musl's count and bounds.
Do not include Vest for this format.

**Revisit if** a format without references needs both parsing and
serialization and the library qualifies on the pinned verifier and objects.

**Evidence.** [Library trial](../porting/proof-libraries.md#vest-rejected-for-dns-messages),
[DNS name proof](../../crates/velc-net_unit/src/wire_names.rs), commit `06275877`.
