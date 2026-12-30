# 0028: Bound startup name probes

**Recorded by 2026-12-19 · Scoped trial**

**Context.** Startup can hash or scan many names that cannot bind the
requested symbol. Changing the search must not change admission, owner
precedence or invalid-name handling.

**Tried and found.** A bounded-name rejection probe skipped definite
nonmatches. A query-sized NUL check improved the measured large startup
fixture over the first probe. A later bounded negative index allowed skips
only when built from the same frozen eligible names; it did not rely on
GNU Bloom for completeness. Small and eight-DSO fixtures did not improve
beyond the controls. An out-of-line diagnostic reader regressed startup;
the retained inline form removed that regression in the paired test.

**Good.** A local negative answer can skip work with a proof and still send
possible matches to the original resolution path.

**Bad.** The evidence is startup-only, on specific ELF inputs. The large
case still lagged musl; the trial does not establish general linker speed.

**Decision.** Keep the bounded negative-probe strategy in scope for startup
only and fall back on unsupported or over-budget cases. Do not use it to
change dynamic lookup admission or precedence.

**Revisit if** another layout or workload passes the same-ELF paired tests,
owner controls and invalid-name wrong versions without a new assumption.

**Evidence.** [Startup-name probe and its controls](../startup-name-probe.md),
repository baseline `e6ce8a1c` (record present; original decision date not recorded).
