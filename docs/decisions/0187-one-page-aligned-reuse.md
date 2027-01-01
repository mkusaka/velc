# 0187: Reuse one direct page for aligned allocation

**2027-01-01 · Adopted**

Step 122 survey 53184945235 found `posix_memalign(64,512)` followed by
`free` at 32× static musl on Arm and 45× on x86-64. The alignment request
bypasses the small pools and the existing mapping cache; it maps and
unmaps every time. Musl 1.2.6 takes a larger mallocng slot and adjusts the
user pointer (`src/malloc/mallocng/aligned_alloc.c`).

Add one 4 KiB drawer using the existing whole-mapping transfer contract.
After taking the mapping, the current request computes its own alignment
and installs a fresh header. On free, the mapping owner publishes the
base, not the old user pointer; a full drawer still unmaps. The ordinary
pool, larger recycling rows, interposed entry routes, and mmap-only
profile keep their old policy. Callers that require zeroes never take
this drawer. There is no new trusted body; the mmap, single-owner
exchange, and publication assumptions are the existing ones. Requested
idle mapping capacity grows by 4 KiB, still below 4 MiB; the kernel can
round the new mapping to a larger page. No extra reclamation claim for
an allocation in flight during fork.

In 53187333621, the 16-call trace fell from 16 mmaps/16 munmaps to 1/0 on
both CPUs. In the complete paired survey, the target dropped from
6,153/6,131 to 20.2/20.2 ns on Arm and from 4,997/5,033 to 7.6/7.8 ns on
x86-64 (pad0/pad112). Both links beat musl. The Arm rerun also identified
a short alignment/16/4096 control movement to check separately. The
unrelated sliced `fread` movement had similar A/A spread.

The fixture checks the cache's one-page capacity, reuse with a different
alignment, mmap-only behavior, fork ownership and payload through realloc.
The wrong versions try to borrow the wrong extent or return the user
pointer instead of the base. Initial benchmark attempts stopped at a
native initializer brace lint; the final block binds the drawer before
forming its one-element array.
