# Cancellation state, explicit checkpoint and request

Enabled, disabled and masked are per-caller states. The optional old state
is written only on valid requests, and enabling does not deliver a pending
request by itself. The explicit checkpoint acts only on the calling thread
and only when a request is pending and enabled. It runs cleanup handlers
and thread-specific destructors and publishes PTHREAD_CANCELED to the
joiner.

pthread_setcancelstate and pthread_testcancel are weak aliases of strong
hidden partners in the archives, which are local in the DSO. Private
metadata and ticket posting stay hidden.

The fixture cancels only its own joinable worker. One static program uses
the hidden self-issued ticket; the others, the reference and the PIE run
under both interpreters use pthread_cancel. Cancellation of blocking calls
is covered by tests/aarch64/threads.
