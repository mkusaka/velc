# Exact-size native allocation reuse

Only direct mappings with the original base plus a 32-byte user offset are
eligible. Each slot holds one whole mapping. A full row unmaps the incoming
mapping. The first eight slots (four for 132 KiB) are 64 bytes apart. The task ID only chooses
which to probe first. Each scan visits the row at most once, so concurrent
calls can miss a slot.

| Exact extent (KiB) | Slots before | Slots now | Maximum idle request (KiB) |
| ---: | ---: | ---: | ---: |
| 8 | 1 | 64 | 512 |
| 20 | 1 | 64 | 1280 |
| 36 | 0 | 32 | 1152 |
| 68 | 1 | 8 | 544 |
| 132 | 0 | 4 | 528 |

Two threads can exchange 32 blocks each in the two smallest rows. Limiting
larger rows keeps the aggregate requested length below 4 MiB (96 → 4016 KiB).
The kernel rounds each mapping up separately. Idle limits in KiB are
96 → 4016 on 4 KiB pages, 128 → 5824 on 16 KiB pages and 256 → 12032 on
64 KiB pages. Fully touched mappings can stay resident after free and count
against address-space limits. These bounds exclude live blocks, small pools,
metadata and operations in progress.

The allocator does not drain the rows under pressure. A failed allocation
can report `ENOMEM` while other sizes sit idle. The retry below changes the
requested length only; it does not release other mappings.

Live mapping lengths do not change. Ordinary malloc requests needing 12 or
16 KiB still use the 20 KiB extent: at most 8 KiB more requested per live
block before kernel page rounding. If that mapping fails, retry the original
length before setting errno.
The native small pool and mmap-only profile remain unchanged. calloc skips reuse of these direct mappings and still
takes the existing zeroed/scrubbed small allocation routes. The same real
allocation header is republished on reuse and stays eligible for native
mremap under unchanged conditions.

Only the exchange winner owns the handed-off mapping. The short executable
Verus check covers the exact extent-to-row partition, scan bounds, ownership
on each successful or failed exchange and the aggregate requested length,
assuming the single-slot contracts. It does not prove the Linux memory
model, mmap/mremap effects or fork atomicity. In-flight operations when other
threads fork are not claimed to be reclaimed in the child; ordinary inherited
available slots are valid private mappings, independently consumed by child
and parent. The fixture covers these normal ownership paths, live address
uniqueness, byte retention and ENOMEM rollback.
