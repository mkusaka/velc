# 0257: Buffer legacy crypt input up to each block boundary

**2027-01-02 · Adopted**

The Arm legacy `crypt_r` fixture lost 70–72 µs per call to musl. Velc
fed its private MD5 context a byte at a time even when callers already
had a contiguous input slice. Copy up to the end of the current block,
then compress exactly when it fills, as the reference does. The same
buffer receives the same bytes in order. Keep the existing digest
arithmetic, padding, length field, iteration count and public result
unchanged. This is legacy interoperability, not a credential policy.

Native trial 53235132938 reduced the original fixture 507/508 to
315/315 µs on Arm against musl 436/437, and 267/267 to 242/240 µs on
x86-64 against musl 266/264. Block-boundary inputs improved too; the DES
control did not regress in both layouts. The proved span in the next
trial initially used mismatched types in a specification comparison
(53239091053); use an integer comparison without changing runtime code.
The claim is bounded copying and a full-block trigger. Existing known
vectors and static musl parity check the unchanged digest, not a proof
of its cryptographic properties.

53243097554 passed the native focused checks but hit the inherited
x86 getlogin entry row. The updated step 127 base supplies that row.
