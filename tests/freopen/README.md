# Native freopen without a filename (Linux x86-64)

The pinned profile retains the actual descriptor and access rights. Linux
F_SETFL applies the requested status flags, including append, without
reopening or truncating, and the e modifier sets close-on-exec without
clearing an existing setting on later ordinary reopen. Compared with a
named reopen, EOF/error flags survive the NULL form, while buffer direction
and orientation reset. The valid seekable stream is first synchronized to
its logical position, and a NULL-path nonseekable pipe discards unread
prefetch when the attempted seek reports ESPIPE.

On failure the lock guard is released before disposing of the FILE, so an
owned fd or descriptorless cookie is closed once and a memory stream's
published allocation remains caller-owned. The fixture uses the same
native client object in pinned musl and three velc linkage profiles, plus
an injected ENOSPC control on actual pending FILE output. Output flush
failure is intentionally reported by velc and does not attempt mode
reset; this retains velc's previous fail-closed output policy rather than
musl's ignored fflush result. Concurrent lifetime destruction is not
defined; the synchronization fixture covers successful reopen while a
different thread temporarily owns the ordinary stream lock.
