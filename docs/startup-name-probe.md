# Verified bounded-name rejection probe at startup

The loader can reject a definitely different public name without hashing its
entire string when the already bounded, frozen dynamic string table ends in
NUL. Each existing in-range and nonempty check is preserved, matching names
still take the original hash/owner/address path, and nonterminating table tails
take the original search. No change to supported ELF versions, TLS,
relocation kinds, provider precedence or protected-symbol policy is intended.

The candidate was evaluated on exact S83 artifacts by changing only the
verified/ordinary-equal loader object. Two warm paired experiments gave
specific SQLite/zlib exec-to-main times of 3154 to 1362 and 3326 to 1403
microseconds, approximately 57% less time versus that baseline. The small
and eight-direct-DSO controls did not show a reproducible performance gain,
and pinned musl remained faster in these fixtures. Both A/A lanes, raw data,
actual owner/constructor and missing-DSO controls, and replay sources are
in the separate startup-name candidate benchmark evidence. These results
are neither a general performance statement nor a new complete release replay.

A follow-up checks the query-sized terminating byte first, only after the
existing bounds guard. Equality still demands the same full bytes and first
termination; a valid nonmatch and an invalid name remain distinct. Two paired
warm small/SQLite-zlib/eight-DSO trials of this isolated follow-up found the
large case roughly 22–23% lower than the first probe variant, at about 1.06ms.
Neither small nor eight-DSO showed a clear general improvement. All scoped
native behavior, ELF/protected and live proof-negative controls were rerun.
These measurements retain the same S83 archive and replace only the checked
loader, rather than timing unrelated additions in this candidate.


## Executable SysV hash witness (proof only)

The actual name reader starts at seed zero and establishes the exact
32-bit wrapping SysV recurrence for every byte before the first NUL.
Byte-identical names have equal calculated hashes even when read from
different mapped string tables. Both existing lookup successes establish
that the query hash matches this byte-derived value. There is no change
to lookup decisions or bytes, no claim that a hash table indexes every
eligible symbol, and no use of GNU Bloom for admission, precedence, or
relocation. Raw read-only mapping remains the existing reviewed adapter.
The real seed-one mutation accepted by the old proof is now stopped
before object generation.


## Checked ELF64 symbol fields

The existing admitted symbol reader now checks, from its existing
read-only byte view, all six ELF64 symbol fields at their little-endian
offsets. Two reads of the same admitted slot have the same model. A
wrong (still in-range) field and a wrong (still in-range) slot are
independent proof-negative cases. The raw struct-reader trust adapter
is removed; raw mapped bytes remain an unchanged trust boundary.
The candidate does not parse arbitrary upstream images, change lookup
priority, use GNU Bloom, or remove the existing linear policy. An
early diagnostic form regressed startup because it out-of-lined fetch.
The retained inline form did not reproduce that regression on the
targeted same-ELF/A-A comparison; no universal latency claim.

## Bounded startup-only negative membership check

After native startup admission, at most one dependency (the largest eligible
one in the existing scope) receives a local 2,048-bit two-mark index. The
builder uses only the loader's actual eligible symbol rows, decoded by the
existing verified byte reader. It uses the existing SysV name hash, not
unverified linker-produced GNU Bloom or hash-table completeness. Only admitted
128–4096-row objects with a string table no larger than 64 KiB are considered.
Cumulative successful name reads are also limited to 64 KiB (one additional
failed or over-budget read cannot exceed the 64 KiB table). Failure to build
or apply the summary always uses the old implementation. The local index
lives only across these startup relocations, against the same immutable
symbol and name spans. It is not shared with runtime dlopen or the TLS search.

The proof establishes that every matching eligible slot has both marks, and
that no invalid name can occur on a table where the summary applies. The
actual skip guard proves there is no possible answer at that exact hash and
module. False positives still take the original scan, preserving candidate
order, weak definitions, resolution, and the first invalid-name stop. Four
negative tests reject removing a mark, bypassing the module key, ignoring an
invalid name, and exceeding the stated budget. Normal GNU and dual-hash
fixtures cover small, indexed, and over-budget objects with strong/weak
owners and a following DSO. Existing TLS, lifecycle, protected visibility,
and runtime ordering remain separate scoped checks rather than assumptions
about arbitrary ELF, versions or the full upstream loader.

On the measured CPU and warm pinned musl/velc same-ELF setup, the
SQLite+zlib workload (two seeds, interleaved identical-binary A/A lanes)
improved over the preceding candidate, with paired median ratios about
0.85 and 0.84. Small and eight-DSO fixtures were within control variation.
The SQLite+zlib path remained about four times the fixed musl time.
This is not an execution-speed, general dynamic loader, or glibc claim.
