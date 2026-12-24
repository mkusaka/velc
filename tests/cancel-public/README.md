# Public cooperative cancellation state and explicit checkpoint

This exposes exactly pthread_setcancelstate and pthread_testcancel.
Enabled, disabled and masked are per-caller states. The optional old
state is written only on valid requests; successful enabling does not
deliver a pending request by itself. The explicit checkpoint acts only
on the calling thread, only when enabled and pending. It uses existing
native pthread_exit to retire the lease, run cleanup and thread-specific
destructors, and publish PTHREAD_CANCELED to the joiner. It is not
safe to call asynchronously or outside a valid application checkpoint.

No public pthread_cancel, pthread_setcanceltype, cancellation of
blocking syscalls, PC rewriting, asynchronous delivery or user-callable
ticket capability is provided. The public ABI names are weak aliases
of the corresponding strong hidden partners in archives, local in the
DSO. Private metadata and ticket posting stay hidden.

The common fixture invokes public state/checkpoint functions for a
private joinable worker. Static velc transports use the real hidden
self-issued ticket and reference musl uses its actual pthread_cancel
on the fixture's private worker. The same fixture object uses neutral
transport for owned dynamic and musl-hosted PIE no-request checks:
a dynamic application cannot import the private ticket endpoints. No
thread outside the fixture or other process is sent any request.
