# Cached fgets and fgets_unlocked

An already-admitted input window, without pending output or pushback,
can be scanned up to the smaller of its unread extent and the remaining
destination payload space. The implementation copies only through the
first newline inclusive, leaving a byte for the trailing NUL. Advances
are of copied bytes only. Empty cache, pending output, pushback, retries
and condition flags use the original scalar route. The existing line
result handling is unchanged, including returning NULL with partial
non-EOF input errors without appending a NUL.

The executable window and earliest delimiter computations are checked;
the destination loop keeps its strict terminator bound. The reviewed
cached_line adapter attaches those bounds to actual raw FILE and
destination effects; pointer lifetimes, non-overlapping valid C input
and output storage, physical copy, cursor side effects and locks are
not proved by this adapter.

Native fixtures use only an owned tmpfile and an owned nonblocking
pipe. One C object checks exact embedded NUL bytes, truncation and
newline boundaries, pushback, cursor and output guards, cap=0/1, EOF,
and a partial EAGAIN followed by successful retry on pinned musl and
native static/owned PIE (plus the same PIE under the pinned runtime).
