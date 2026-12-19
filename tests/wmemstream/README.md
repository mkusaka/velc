# Native POSIX wide memory stream (Linux x86_64)

The returned stream is wide-oriented at open, captures C/C.UTF-8 stream
encoding, and has no descriptor. Default writes (including wide formatted
output) use the real FILE byte transport and shared incremental codec.
Published lengths and committed positions count 32-bit wide characters.
With explicitly supplied output buffers, pinned musl's ftell also adds
the still-pending encoded byte count until a flush. A caller-supplied
buffer reserves an 8-byte prefix. A null or undersized buffer retains
existing capacity rather than allocating a replacement; exactly 8 bytes
means zero usable capacity. Line buffering publishes through a completed
newline, and full buffering publishes on flush, seek, or close. Successfully grown storage is zero-initialized; forward-seek holes
read as zero in the published allocation. As in the pinned reference, the
published count follows the write cursor after overwriting, but seeking does
not itself truncate, grow allocation, or publish. The normal unbuffered
profile publishes immediately; closing leaves the last buffer to the caller.
Opening never publishes until all required allocations succeed.

The native test reuses one C object in both velc linkage modes and pinned
musl static. The separately wrapped native fault test verifies rollback at
each candidate creation allocation and recovery from a failed grow with
unchanged published pointer and length. The pinned libc-test has a
declaration check for this symbol, not an original runtime functional test.

Verus checks bounded seek, buffer extent including a terminator, cursor
advancement, and the existing rollback/free predicate. Codec execution,
pointer provenance, reallocation, caller synchronization and FILE/FFI
effects are separate trust boundaries. On buffered allocation failure the
native stream reports the failure and keeps accepted output for retry
instead of publishing stale data; the caller's buffer is always borrowed.
The explicit buffering tests cover C.UTF-8, the first valid setvbuf call,
and capacity/position/publication/close ownership. Non-C/C.UTF-8 locales
and malformed mixed byte/wide operations have no compatibility claim.
