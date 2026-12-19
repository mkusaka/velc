# Distinct seek/tell API identities

Pinned musl's fseeko and ftello are weak aliases of their respective
hidden locked routines. fseek and ftell are distinct ordinary entry
points. The velc wrappers share the same native locked operations
without taking a second lock or narrowing LP64 offsets.

The same C object runs against pinned musl static, velc static, velc
owned PIE, and that same PIE interpreted by pinned musl. Actual volatile
function-pointer comparisons require distinct addresses, and ELF
checks preserve the weak/default bindings and hidden worker addresses.
The program uses only a temporary sparse file (one byte beyond 16 GiB),
a small owned pipe and a caller-held recursive stream lock. It checks
pending-output positions, large positive offsets and small relative
offsets, buffered reads and pushback, fpos/rewind, EOF, EINVAL and ESPIPE.
The change does not affect the optional getline or stdio alias policies.

The private mode also checks the four static archive entries
`__fseeko`, `__ftello`, `__fseeko_unlocked`, and `__ftello_unlocked`.
The locked names are the strong hidden owners of the public weak aliases.
The unlocked names are distinct strong hidden entries for the same real
seek/tell operations, invoked while holding the fixture's FILE lock.
They are neither SDK declarations nor DSO exports. The static direct-call
test and owned static PIE use the same C object as pinned musl; dynamic
tests exercise only public entry points.

All four private entries have ELF visibility HIDDEN in the static
archive; they are intentionally omitted from the public static inventory
and coverage count. The direct paths reuse the existing executable proof
anchors `stdio::seek_math::seek_origin`,
`stdio::seek_math::tell_origin`, `stdio::seek_math::logical_position`,
`stdio::lines_math::counter_position`, and
`stdio::readbuf_math::unread_total`. The existing public proof
ledger is unchanged. FILE ownership, locks and syscall effects are tested
natively; the arithmetic anchors do not prove those effects.
