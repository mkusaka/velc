# 0115: Carry the FILE lock's slot through its owner word

**2026-12-31 · Adopted**

The automatic FILE guard already checked which acquisition gave it its
share. That proof did not identify which release it observed. Do not tie
the recursive depth word to the owner word or assume a common order for
both. The same direct mechanism as the signed lock suffices: the free word
holds the slot at its exact last write, and a successful acquiring CAS
opens it. A release swap publishes it again.

Use the existing strong unsigned atomic contracts for this effect rather
than introducing a second family of FILE atomics. Other callers of those
contracts supply an empty transfer and discard the observation; this does
not extend their proofs. The relaxed waiter-mark CAS touches an already
held word, so it takes no slot. A terminal owner word is never acquired.
Verus retains ghost stubs during code generation (`verus_keep_ghost`), and
its imported metadata must agree with its proof signatures. Keep the added
argument in that metadata but instantiate the empty wrapper without a
fallback closure in code generation. Keep the original erased shape of the
file-local result tuples.

This checks only the owner word, not the contents of a FILE. Recursion uses
the caller's existing ownership. A final manual C unlock needs the original
share and slot under C3; an automatic last unlock returns what it acquired.
Initialization and fork reset remain C1 and C5 boundaries. The depth and
elision fields do not acquire a multiword ordering theorem. Ticket registration
and admission use the same history as before; only a successful exchange
can admit the registered call. No trusted declaration is added: the existing
unsigned exchange and swap contracts gain the same per-write effect as the
signed versions, and `live_marked` gains the initial-slot premise (C1).

Revisit this mechanism if a path to a free word is added that is not
initialization or a release of the slot. The successive-release litmus
checks the same memory premise; the FILE proof controls individually
weaken the two acquiring CASes and the release, and omit the deposit.
Also check double release and a contended return with the wrong share.
The first code-generation trial emitted different `stdio.o` bytes despite
keeping the executable operations unchanged. Even a zero-sized extra argument can disturb code generation when its
erasure creates a fallback closure.
