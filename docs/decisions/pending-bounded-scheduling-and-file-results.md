# Check more native scheduling and file results

**2027-01-02 · Result checks**

Use musl 1.2.6 sources for the native requests and result rules. The
`getgroups` x86-64 assembly moves into the same inline instruction leaf
used by the Arm build. The Rust caller still selects the number and packs
both operands. Confirm native release objects and ABI before hand-in. The
other product edits in this trial are test module registrations only.

`sched_getcpu` checks the kernel path and private CPU output. On x86-64 it
excludes musl's vDSO cache and dispatcher, so it does not count toward the
shared complete tally. `timespec_get` checks the shared clock boundary and
both TIME_UTC branches, not how the underlying clock service tells time.

`pselect` and `ppoll` check the native timeout image, NULL cases, and
mask size; the modeled kernel overwrites the scratch timeout to test the
caller's input frame. On Arm, velc passes a null mask-package pointer for
`select`, unlike musl's two-word package with a null mask; do not give
`select` a matching-requests verdict. `readlink` and `readlinkat` check the
private one-byte request and zero result when the caller capacity is zero.
`getrandom` checks syscall and cancellation routing, not entropy quality.
Kernel I/O, signal delivery, and cancellation effects remain external.

Directory metadata checks use the cached values. `closedir` binds close
and free order, identity and result for a live handle. `seekdir` and
`rewinddir` execute the uncontended lock path only; the atomic ledger
records result coverage without an ordering claim. `posix_close` compares
the delegated close, independent of flags. Check the actual no-op entry
bodies for legacy account and host/service databases. Attribute an alias
only after the native assembly gate confirms its ELF entry is exactly the
checked body, in the archive and DSO.

The initial registrations accidentally put these controls in the x86-64
list only. The Arm trial did not count as a hand-in. Move them into the
shared list; require the full set of exact refusals on each CPU.

An address unequal to the caller's is not sufficient evidence of a writable
scratch byte. The readlink model now writes that byte through the native
operand. Check both an opaque zero-capacity caller pointer and an observable
caller byte, and refuse forwarding the caller byte instead of scratch.
