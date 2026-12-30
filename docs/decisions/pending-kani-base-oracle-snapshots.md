# Use pre-call state in base leaf oracles

Review 138 found a source-clobber blind spot in the owners trial. The same
live-source comparison appeared in seven velc-base checks: `slice_of`,
`copy`, `Text::first`, native `Text::slice`, `cells_of`, `read_byte`, and
`record`. Compare results to an independent pre-call snapshot and check
that the input array, string or vector is unchanged. This does not add
credit for permissions or the provenance of an environment pointer.

Existing domains, unwind limits, clauses and wrong bodies are retained.
For the raw-pointer calls, add well-defined clobber controls in the
staged body: flip the first nonempty slice byte, replace a nonzero
string byte while keeping the terminator, or null out the selected
pointer in the fixture vector. The mutation occurs before reading or
returning the view. `copy` and `cells_of` receive real shared Rust slices;
writing through those slices would itself be undefined behavior. Keep
those checks' short-copy and null-pointer controls instead.

`Room::array` and `read_pair` already used independent value snapshots.
`Room::over` and `present` compare to independent lengths or indices.
The five `base-state` checks use independent scalar values even when
they also read the updated atomic-free cell or stack word.

Trial 52862754532 refused all five clobber controls on both CPUs (153 s
AArch64, 125 s x86-64). Replay the `core` suite as in record 0043,
including the two named native `Text::slice` controls. These are changes
to staged checks only; shipped bodies, guarantees and domains are unchanged.
