# Check partial-item reads and untouched native outputs

Step 128 review points 4 and 5. Use musl 1.2.6 `src/stdio/{fread,getw}.c`: a
short read can change any proper prefix of the integer while returning zero
items, independently of errno. The short-read control returns the local word
when it is nonzero and must fail at the `getw` result assertion.

The unlocked stdio checks now compare all live `FILE` members and every
buffer word not specified to change. Symbolic stream metadata includes the
backend, cookie, list links, line storage, encoding and both lock words.
Addresses are opaque and no buffer data, I/O, locking or ordering is proved.
The cookie-clearing control must fail at the metadata frame assertion.

Keep initialized result canaries and admit a writable but uninitialized
result for both native filesystem views. The kernel model writes its private
scratch only on success. Check caller words and canaries on initialized paths
and enable the pinned Kani uninitialized-memory check on the untouched paths.
A bad failure-path store must reach the caller-frame assertion.

The unread-window model now also admits an uninitialized length when no bytes
are available. Signal masks already used optional uninitialized output; turn
on the same check and preserve the input image. Add initialized and
uninitialized output storage to the alternate-stack adapter's existing
opaque kernel model. Neither signal test proves what the real kernel writes.
The other step-128 calls are status-only, model their I/O at the delegate, or
have no caller-owned output frame to read. No runtime code or trust changes.