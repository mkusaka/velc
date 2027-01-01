# 0140: Index contract checks by CPU

**2027-01-01 · Adopted**

The old index pooled identically named checks across architectures. It could
accept a common contract assignment even after one target's check was renamed
or removed. Index the check and target together. Respect declaration `cfg`
and the runner's foreign-source suffix, in the default native check profile.
Unknown check configurations fail closed. A common contract needs the named
check on both CPUs; a target-specific row needs it only on that CPU. The
wrong-version table also needs its named check on every target it requests.

`tests/contracts/test_table.py` starts with a same-name check on both targets,
including a compound x86-64 predicate. Renaming just the x86-64 check loses
only that side. A hook in an Arm-only source is indexed only for Arm.

The current rows have no newly uncovered contract on either CPU: 208 Arm
and 199 x86-64 check variants all have matching assignments. The 76 already
unassigned contract rows keep their reasons; no substitute tests or coverage
claims were added. The derived PBT table is unchanged. This is an availability
check, not a claim that a particular run took place or that every assertion
exercised all of a contract.
