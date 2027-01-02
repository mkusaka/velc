# Carry the wide-fill result in the destination loan

Trial the existing scalar word loop with the same cell-level `put` that
`Room::set` calls, so its postcondition can return the rights to the C
entry. The uniform-byte path must pass exactly four bytes per word to
owned `memset`. V19 names the byte-fill-to-word bridge under V3; the
nonuniform path should require no new trust. Either route returns the
original destination. A zero count needs no storage, and the result
comparison excludes positive extents that cannot exist on these targets.

Keep only a candidate with an actual owned binding, a failing wrong
version for each route, native parity and unchanged code, or qualify
any code change against the full speed and size gate.
