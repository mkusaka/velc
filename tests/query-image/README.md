# Constructing one DNS question, in memory
res_mkquery only serializes an uncompressed caller-provided name. No server is
contacted, no resolver configuration is consulted, and the legacy additional
data arguments are ignored as in pinned musl 1.2.6. Header byte 3 is 32; both
class and type must be in 0..255 in this particular compatibility API.
No capability for res_{send,query,search} is implied.

The checked leaf admits exactly the supported widths, including an exact fit;
writes one header and two 16-bit fields without changing the encoded name or
the rest of the local buffer; and folds real-clock nanoseconds exactly as the
reference. The packet identifier is a compatibility field, not a cryptographic
randomness guarantee. C pointer validity, the clock and final copy remain
ordinary native boundaries. On a failed or out-of-range clock the candidate
returns -1 without committing output; musl's unchecked clock failure is not
treated as an oracle.

A common SDK-compiled object checks an independent label encoding, all bytes
and canaries, status and errno. 1386 cases run as static musl / native and as
one unchanged PIE with either interpreter. Only the two wall-clock-dependent ID
bytes are masked for those independent real clock calls; two more static arms
use identical deterministic timestamps and check those bytes, number of clock
calls and exact outputs too. C11/C++17 SDK function-pointer assignment objects
are byte-compared separately. This exercises only local memory and CLOCK_REALTIME.
