# Try one body for resolver canonical-name copies

**2027-01-02 · Trial in progress**

The native `getaddrinfo` attribution (53268130481 and 53271794568)
contains the hosts, DNS answer, DNS search and name lookup paths but
no separate `set_text` symbol. These paths have five call sites for the
same bounded canonical-name copy. Keep one executing body rather than
inlining it into all callers. Preserve the verified byte-for-byte copy,
terminator and untouched tail, with no resolver protocol, allocation,
trust or ABI change. Check actual linked bytes and paired native timing
before adoption, especially numeric and local-name lookups.

The outline (53301709129) grew both x86-64 `getaddrinfo` layouts by 88 B
(48 text, 40 read-only/unwind). It emits a 59 B `set_text` plus caller
costs. Instead try bounded slice copies in the canonical setter and the
search-domain join. They use the existing slice copy contract and
compiler lowering, retain the original terminator, dot and untouched
tail, and need no new C hook. Keep controls for a wrong terminator and
wrong join separator. The combined revision verified all named bodies
with 215 items but failed the 218-item inventory floor (53302692086);
its linked build kept `panic_fmt` under `from_dns_search` (53302686364).
Keep the original proved join loops. Prove the canonical copy prefix
and unchanged tail as its own obligation, and use a nonpanicking
checked range for the destination. Do not change the inventory floor.
That revision (53303906310) changed no x86-64 `getaddrinfo` size buckets.
Restore the setter and isolate the search-domain join: prove its suffix
bounds and exact copy window, using a checked range instead of
`split_at_mut` under an erased proof precondition. The full join
postcondition and the verification inventory floor stay unchanged.
