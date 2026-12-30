# Exact-size native allocation reuse

Only direct mappings with original base plus 32-byte user offset and one of
the exact 8, 20 or 68 KiB extents are eligible. Each private atomic slot holds
at most one detached mapping, at most 96 KiB in aggregate as requested from
the kernel. The kernel counts whole pages: with pages of 16 KiB a full set is
128 KiB, with 64 KiB 256 KiB. There is no promise of immediate RSS reclamation or an
unchanged resource-limit policy when that fixed charge matters. A full slot
unmaps the incoming mapping. Ordinary malloc requests needing 12 or 16 KiB
use the 20 KiB extent too: at most 8 KiB more requested per live block, before
the kernel rounds to its pages, with the original length retried on mapping
failure before setting errno.
The native small pool and mmap-only profile remain unchanged. calloc skips reuse of these direct mappings and still
takes the existing zeroed/scrubbed small allocation routes. The same real
allocation header is republished on reuse and stays eligible for native
mremap under unchanged conditions.

Only the exchange winner owns the handed-off mapping. The short executable
Verus check covers the exact extent-to-slot partition, not the Linux memory
model, mmap/mremap effects or fork atomicity. In-flight operations when other
threads fork are not claimed to be reclaimed in the child; ordinary inherited
available slots are valid private mappings, independently consumed by child
and parent. The fixture covers these normal ownership paths, live address
uniqueness, byte retention and ENOMEM rollback.
