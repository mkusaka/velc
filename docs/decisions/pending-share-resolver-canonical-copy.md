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
