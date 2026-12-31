# 0076: Check allocator mapping and bank boundary effects

**2026-12-31 · Adopted**

Execute the shipped Rust outside the instruction sites in Kani with
memory and initialization checks. Only the digest-checked x86 assembly
and the AArch64 logical syscall/thread-register calls are staged. Pin the
Verus clauses for review, but check effects rather than erased rights.

| Body | Exact fixture and effect | Wrong body |
|---|---|---|
| `map` | Length 1–4096, aligned local backing, success or each errno 1–4095. Check all six logical operands and the pointer or exact errno | Flip the low bit of the errno |
| `unmap` | Same extent and address domain; raw reply 0 or `-errno` for every errno 1–4095. Check one syscall with base and length, regardless of status | Increase length by one |
| `remap` | Old length 4096, new length 8192 on aligned local backing. Success at the same or different address, or each errno 1–4095. Check the five supplied operands, outcome and successful address | Shift the successful result by one byte |
| `task` | All u32 task IDs and neighboring words in a local record. Read the task word at offset 48 | Flip the low bit of the result |
| `Tier::new` | One fresh tier, every hot slot and berth sampled by symbolic indices. Check zero hints and null berths | Initialize hints to one |

The three kernel models also have a wrong operation number, and the
thread-register model has a one-word shift. Both kinds of control must
fail a named effect check. No explicit unwind overrides. AArch64 uses
logical syscall numbers, not native translation. These fixtures do not
map or unmap memory, test native TLS, show payload preservation or
zeroing, establish observed ghost ownership, or exercise other threads.
No function or loop contracts could extend these fixtures.

Replay `bridges` via the trusted-leaf workflow, or use
`verification/bounded/trusted/check.py --suite bridges` with the
pinned tools. The original core, owners and stdio routes stay intact.
