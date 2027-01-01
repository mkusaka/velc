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
