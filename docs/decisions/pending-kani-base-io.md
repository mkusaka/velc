# Check five thread-record and kernel-call bridges

Run the shipped Rust wrappers with Kani memory and initialization checks.
Model the digest-checked thread-register or kernel instructions, or stub
the linked C errno lookup. These are executable effects; the text checker
also binds the original requires/ensures and their named spec helpers.

| Body | Exact fixture | Wrong body |
|---|---|---|
| `errno_pointer` | One fake thread record of sixteen initialized i32s; check the pointer to byte offset 52 | Advance one extra word |
| Raw `set_errno` | Same shape, arbitrary initialized words and any i32 to store; check one symbolic index anywhere in that frame | Flip the error code's low bit |
| `errno::place` | Linked C stand-in returns the first of two local initialized i32 slots | Return the second slot |
| `open_call` | Four initialized path bytes; terminator at offsets 0–3 with nonzero prefix. Operation 2, all usize flags/mode/reply and unused plan fields. Check one forwarded call, all six arguments, return and path frame | Exchange the flags and mode |
| `close_on_exec` | Any usize fd and modeled reply; exactly one call with the operation and six arguments | Clear `FD_CLOEXEC` |

The wrong models return a shifted thread pointer, use the other C slot or
record a wrong syscall number. All three must independently fail a named
check in the unchanged wrapper. `open_call` uses unwind 6; no explicit
limit in the other cases. The thread fixture is a prefix of a record, not
TLS or a scheduler model. The kernel model observes arguments and returns
one word; it establishes no actual syscall translation, path access,
descriptor behavior, or ownership. No function or loop contract widens
these one-call domains.

Replay the `base-io` trusted workflow dispatch or use
`verification/bounded/trusted/check.py --suite base-io` with the pinned
Kani and vstd. The core push gate keeps its existing scope.
