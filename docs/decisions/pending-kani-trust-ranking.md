# Rank trust sites without changing their verdicts

Use the checked-in trust ledger and verdicts, the reviewed snapshot, and
possible call edges from the proof-map implementation. Count a public name
once per row across reaching targets, with a second count that includes
partly checked entries. Keep distinct unsafe sites and retain pins for
bodies missing from the ledger. These are possible dependencies, not SMT
proof dependencies: name resolution can overcount and can miss indirect
calls, macro expansions and ghost-only links. A count of zero is not an
independence result.

A previous full trial (52858902095) listed 5,633 sites in 41 seconds on
x86-64. The first strict count was six for `caller::show`; four each for
`errno::load`, `Settled::get`, `auxv::pairs` and `auxv::read_pair`.
That trial's evidence labels omitted reading and missed some modeled
callees. Distinguish named Kani checks, modeled checks, existing native
or recorded PBT/fuzz tests, the annotation's reading label, and missing
evidence in those inputs. Only the existing annotation basis and passing
PBT/fuzz receipts feed these labels. They do not ingest CI or mutant logs,
and function-level test coverage says nothing about an individual clause.

Run `python3 verification/bounded/trusted/rank.py` for a TSV, without
regenerating the checked-in tables. `python3 -B verification/bounded/trusted/rank_test.py`
checks the labels, including that a limitation note does not grant Kani
credit and a missing receipt does not become a false negative claim.
