# Live musl stdio extensions

These BSD/GNU calls expose the actual native FILE buffer state and mutate it
under the same native lock. Purge discards both pending output and read-ahead/
pushback without moving the descriptor or clearing EOF/error. Buffer wrappers
implement pinned musl initial configuration, its 8-byte caller-buffer
reserve, and preserve the native default for undersized caller buffers.
The pinned __fsetlocking is an intentional compatibility return of zero; it
does not disable our native locks. Pinned _flushlbf flushes all output streams,
not just line-buffered ones, as does this implementation. Borrowed read
buffer pointers and update-stream direction-query extensions are not included.
