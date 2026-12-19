# BSD/GNU fgetln

The returned data belongs to the FILE and excludes a terminating NUL from
its advertised length, even when it contains embedded NUL bytes. The
returned pointer is borrowed and is invalidated by the next mutating
stream operation or close. Callers needing to keep it must copy the exact
length while retaining exclusive access. No line means null with the
length slot unchanged.

A complete line already present in the actual contiguous FILE buffer
(including pushback) is returned without allocation or copying its body.
The slow path uses real getdelim and retains a per-stream spill allocation.
Reallocation failure preserves the previous storage for reuse or close.
Allocator call counts and failures during the EOF-only path are not claimed
to match musl's policy, which may attempt an allocation at EOF. The actual
EOF/error marks and ordinary stream positions are tested against musl.

The proof covers earliest newline/end and consumed count. FFI pointer
lifetimes, native allocator/FILE locks and physical I/O are trust boundaries.
