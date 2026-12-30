# 0028: Bound startup name probes

**Recorded by 2026-12-19 · Historical; replaced in the shipped loader**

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

**Decision at the time.** Use the filter only at startup and fall back when
it cannot apply. The current loader has no `StartupFilter`: it uses SysV or
GNU table lookup, including the GNU Bloom check. The reason for replacing the
old filter was not recorded in these sources.

**Revisit if** another layout or workload passes the same-ELF paired tests,
owner controls and invalid-name wrong versions without a new assumption.

**Evidence.** [Startup-name probe and its controls](../startup-name-probe.md),
`e6ce8a1c:crates/velc-loader/src/binding.rs` (first available record;
original date not recorded), and current [lookup](../../crates/velc-ldso/src/lookup.rs)
and [tables](../../crates/velc-ldso/src/tables.rs).
