# 0302: Keep resolver TCP send setup inlined

**2027-01-02 · Trial not adopted**

The `getaddrinfo` attribution has no separate `send_parts` body even
though DNS-over-TCP Fast Open and subsequent writes both use it. Try
one body for the slice and `sendmsg` header setup, with no change to
byte ranges, flags, addresses, raw syscall, cleanup, cancellation or ABI.

| Outline | x86-64 default / alternate | Arm default / alternate |
|---|---:|---:|
| Verified wrapper | 0 / 0 B (53311185334) | +352 / +360 B (53311200587) |
| Header and raw-send body only | −40 / −40 B (53312042361) | +340 / +348 B (53312935423) |

The wrapper moved 64 B from text to unwind on x86-64. Arm text grew
416/424 B and unwind shrank 64 B. The header-only outline traded 96 B
of x86-64 text for 56 B of unwind, and added 404/412 B of Arm text
while dropping 64 B of unwind. Data, BSS and pinned musl sizes did not
change; all native attribution witnesses ran.

The wrapper passes verify 53311193225/53311599016 and assembly
53311612709/53311606431, with x86-64 wrong skip 53311622258 and all
3,314 proof-map rows unchanged. The header-only x86-64 verify
53312049927 passed; exact assembly jobs 53312949796/53312942905
failed, and the local proof-map check rejected the changed `send_two`
annotation digests. No annotation or premise changed to get a pass.

Reject the larger Arm links and the small or zero x86-64 benefit.
No paired timing qualification, runtime or harness change ships.
