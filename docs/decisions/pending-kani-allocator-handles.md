# Check the allocator's single-thread handle effects

Exercise the shipped Rust bodies with memory and initialization checks on.
The drawer fixtures stand in for one or two distinct page-aligned 4096-byte
mappings. The bytes are not initialized or read; only the atomic pointers
are observed. No Linux mapping, deallocation or concurrent ownership
transition is checked. The class fixtures use any of the nine live static
classes, not fabricated or dangling class references.

| Body | Exact fixture and check | Wrong version |
|---|---|---|
| `Drawer::empty` | One fresh drawer, erased length; its atomic pointer is null | Initialize the pointer to a non-null dangling handle, never dereferenced |
| `Drawer::take` | One drawer, null or one live mapping handle; return the previous handle and leave null | Load without clearing |
| `Drawer::put` | Incoming live handle, drawer null or containing a different live handle; accept only when empty and preserve an occupied handle | Compare-exchange with null instead of the incoming pointer |
| `Berth::look` | Empty or any one static class published before the read; return that identity or no class and preserve the stored handle | Read null instead of the atomic |
| `Berth::fill` | One empty berth, any one static class; store that class's address | Store null |
| `address` | Any one static class; return its address | Return null |

All six use the default unwind limit. Cases compare to independent
pre-call pointers, not a possibly changed value loaded after the call.
The clause comparison also binds named view helpers. The projected
pointer effects do not establish erased lengths, capacities, ownership,
publication order or exclusivity under contention. The executable
assertions are labeled effects, not checks of those ghost ensures.

Replay `python3 verification/bounded/trusted/check.py --suite owners`
with pinned Kani and vstd, or dispatch the existing manual owners sweep.
No new push trigger or shipped code change is needed.
