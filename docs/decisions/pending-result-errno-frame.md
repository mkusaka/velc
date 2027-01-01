# Pending: Carry an errno write frame through checked C entries

**2027-01-01 · Trial**

A ghost optional result can be fabricated without a store and cannot
exclude another store. Instead the C boundary lends a non-copyable
history token with private fields and no public mint. `set_framed`
updates that same token from the actual store operand and increments
its unbounded write count. An unchanged token excludes even a write
of the preexisting value. A9 supplies the current-thread word and
rules out writes behind the token during the checked call. The C ABI
erases the tracked argument under U3; E14/E16 or E15 still explain how
the native write gets its address.

Keep the framed call chain's Verus invariant mask empty. Unframed
errno writers and unmodeled foreign calls do not carry that mask, so
an extra call cannot silently avoid the token. A control inserts a
framed store in the supported selector branch without changing any
specification, and a separate bypass control tries the unframed API.
The existing source/native control independently changes a supported
-1 result's observed errno while leaving its numeric result alone.

The first trial on both CPUs refused `NoCopy` as an unsupported type
in a checked struct. A tracked struct without a `Copy` implementation
already supplies the linear borrow. The count and actual operand are
ghost fields; a ghost receipt cannot be assigned to a tracked value.
Public specification accessors must inline to avoid emitted panic stubs.
The standard null constructor has an unconstrained mask; comparing the
end-slot address to zero keeps the same native branch and admits the
checked path. The verifier receipt now follows the executing scanner,
end-slot write and report in place of the deleted association helper.

The narrow scanner supplies the maximal subject sequence and exact
value, saturated endpoint or no conversion. The entry borrows input
through the first zero only for supported bases, and a separate pointer
slot only when the end argument is non-null. The proved store keeps the
source's provenance. The error branch writes EINVAL or ERANGE through
the same history; the successful branch returns it unchanged. Check all
six weak spellings against their real archive and DSO entries. Signed
and unsigned tests cover exact limits, bad bases, trailing input and an
absent end slot; they compare current-thread errno with pinned musl.
Wide conversion and `confstr` need their own physical bridges and are
not promoted by this trial. The whole verifier run also checks
`wintparse`, which includes the same scanner: both of its existing pure
`to_byte` projections retain the empty mask without using a frame or
changing the wide behavior.
