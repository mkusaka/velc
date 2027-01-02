# 0208: Publish one address for a specified numeric host

**2027-01-01 · Adopted**

Step 122's invalid numeric host spent time setting up the 48-address
resolver work array before either literal parser had accepted the string.
A non-null host with `AI_NUMERICHOST` can produce only one address or an
error. Use the same literal parser, family mapping and name length check,
and publish only the initialized result and its terminated canonical
name. The hidden caller consumes this prefix; the null host, hosts file,
DNS, service order and allocation behavior still use their existing paths.
The parser calls and interposition are unchanged. No new trusted body.

Changing just the literal scratch copy did not improve the invalid row
(53203552272) and the trial used an unsupported Verus coercion
(53203556326). The single-result trial (53205543521) saved paired medians
of 61/58 ns on Arm and 39/42 ns on x86-64 on that row. The four valid
numeric rows also improved. That trial's let-chain was rejected by the
verifier front end (53205547358); use ordinary `if let` instead. The
local fixture checks numeric success and failure, V4MAPPED, scope bounds,
canonical names and unchanged fallbacks against static musl with network
syscalls denied.
