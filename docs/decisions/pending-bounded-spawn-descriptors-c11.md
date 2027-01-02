# Check native spawn descriptor actions and C11 scheduling results

**2027-01-02 · Result checks**

For musl's descriptor-only spawn actions, compare the error branches,
allocation size, published node, links and neighboring fields. The entry
only touches the head and its previous node; the older chain is opaque
and can have any length. Init accepts untouched head storage. A failed
allocation writes errno and leaves the list unchanged; success preserves
incoming errno. Check both neighboring allocation canaries. Do not infer
the destroy result or effects from a finite list.

The `fchmod` and `fchown` oracles check the direct syscall and the EBADF
probe/fallback. `fchmod` checks the unchanged terminated prefix and unused suffix from
the shared C procfd builder; `fchown` compares the whole native decimal
path image. Raw replies leave the incoming errno visible at each gate.
A negative descriptor does not admit a successful F_GETFD reply in the
fchown oracle. Neither oracle promises actual procfs access.

C11 `thrd_sleep` forwards to the native nanosleep cancellation point and
maps interruption separately without changing errno. Observe a request byte
before modeling a remainder prefix on interruption or copy failure. Check a
symbolically selected byte in aligned byte storage with null, identical and
partly overlapping pointers and uninitialized or canary output. `thrd_yield`
ignores the raw reply. No actual scheduling or cancellation is proved.

Check musl's legacy mknod adapters with a live input device word. The
break wrappers reject any change and only query with a zero increment.
`posix_getdents` rejects flags before any syscall and caps the byte count
at INT_MAX. An arbitrary logical output byte and initialized surrounding
canaries check untouched and partially written kernel replies without
bounding the byte count. No record layout or address-space effects are proved.
The configuration checks compare all selectors and capacities for
`confstr`, and the native Linux startup page sizes for `getpagesize`
(4 KiB on x86-64; 4, 16 or 64 KiB on AArch64). An absent or corrupt
AT_PAGESZ after Linux startup is not a libc caller state.

For thread-local state, keep the native thread-pointer instruction as
the boundary. Check that errno and h_errno select the same logical C
fields as musl, including untouched process h_errno and later values.
The self entries return the installed record; credit their weak names
only after native alias identity. The cleanup pair uses an arbitrary
prior link, observes callback errno and the unlink-before-call order, and
allows errno or node writes when the argument aliases it. An exact staged
replacement of the indirect call observes its operands without jumping to
a symbolic code address. Check arbitrary non-null callbacks; the wrong
body hardwires a single address. No callback internals or cancellation timing
are proved. Compare each live record field by exhaustive symbolic selection.

Trial 53239638038 found that the generated fchmod path can move: it is
returned as an array value, not a promise about the address passed to the
builder. Compare the bytes at the actual syscall operand and the builder's
descriptor. That same trial spent 826 seconds verifying fchown, primarily
on the variable decimal power and division in the oracle. Compute the
same digits by successive division by ten, as in the pinned C routine.
Do not increase the depth, omit descriptor values or drop the controls.
Trial 53244833471 passed fchmod after renaming a binding that shadowed
Verus `real`. Trial 53261620873 hit memcmp unwind; 53263361340 disagreed
on mixed-width memory. Sample a byte in one aligned image, without unfolding
a copy. Assembly 53261632100 stopped at rustfmt; format all harnesses.
