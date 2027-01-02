# Try computing address policy and scope together

**2027-01-02 · Trial in progress**

The `getaddrinfo` address sort computes precedence and label, then
scope, for each destination and selected source. Those callers repeat
the leading-zero scan for loopback and mapped IPv4 classification.
Use one scan for each address and carry its loopback result into the
scope calculation. Keep the existing classification rules, source
selection, ordering key, and public mapped-address contract. Add no
trust or C ABI change.

A host model matched the original classification on 262,528 address
samples. Check the exact mapped-address and scope contracts with wrong
versions, and measure the linked change and paired native timing in
both layouts before adopting. The model is not an executing proof.
