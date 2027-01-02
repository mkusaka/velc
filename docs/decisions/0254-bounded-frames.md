# 0254: Check partial-item reads and untouched native outputs

**2027-01-02 · Adopted**

Step 128 review points 4 and 5. Use musl 1.2.6 `src/stdio/{fread,getw}.c`: a
short read can change any proper prefix of the integer while returning zero
items, independently of errno. The short-read control returns the local word
when it is nonzero and must fail at the `getw` result assertion.

The unlocked stdio checks now compare all live `FILE` members and every
buffer word not specified to change. Symbolic stream metadata includes the
backend, cookie, list links, line storage, encoding and both lock words.
The backend is any of the seven that a live stream can have: descriptor,
first write, cookie, and the four memory streams. A second control clears
the cookie only on the last five.
Addresses are opaque and no buffer data, I/O, locking or ordering is proved.
The cookie-clearing control must fail at the metadata frame assertion.

Keep initialized result canaries and admit a writable but uninitialized
result for both native filesystem views. The kernel model writes its private
scratch only on success. Check caller words and canaries on initialized paths
and enable the pinned Kani uninitialized-memory check on the untouched paths.
A bad failure-path store must reach the caller-frame assertion.

The unread-window model also admits an uninitialized length when no bytes
are available. Signal masks already used optional uninitialized output;
keep it and preserve the input image. Check initialized and uninitialized
output storage with the alternate-stack adapter's opaque kernel model.
The procfd builder model writes only a terminated prefix, not the unused
suffix. A control corrupts the path after the delegate returns.

Trial 53252228275 passed the stdio and short-item controls. Kani 0.69
panicked on `TerminatorKind::InlineAsm` in its initialization pass for the
x86-64 filesystem and signal routes. Do not count compilation as a refusal.
For the filesystem-view proof alone, stage a fail-closed replacement of the
already stubbed native instruction; keep the initialization check on both
CPUs and run the actual Arm number translation. Trial 53255648566 found the
same inline-assembly panic in the previously unstaged Arm gate dependency.
Use a separate build target for each staged Arm package to avoid reusing
an unstaged dependency. Trial 53253327320 rejected the assignment's bare `cfg` and
exhausted the unwind in signal-frame `memcmp`; use a block and compare an
arbitrary selected word without increasing a bound. Trial 53254433205 then
passed the other 12 harnesses but refused initialization tracking through
an array-map shim. Keep the initialized and uninitialized buffers separate
and select their raw addresses instead. The signal frames retain their
native checks without claiming initialization instrumentation or a proof of
the real kernel. No runtime or trust changes.