# 0013: Measure both CPUs and layouts

**2026-12-30 · Adopted**

**Context.** Return values and archive membership can match while speed
or linked size changes. Address placement and predictor state can move a
timing result even without a relevant algorithm change.

**Tried and found.** The survey linked the same static driver with musl and
velc on both targets. A short Arm fill/copy dispatch looked favorable on
some inputs but fixed placements exposed losses for other cases. Repeating
layout controls on another Arm core exposed medium-fill regressions and
the lane reverted the trial. Isolated short cases were not sufficient.

**Good.** A/A, paired cases, fixed-placement controls and linked size can
separate real regressions from layout and VM variation.

**Bad.** Pinning one layout can conceal an affected case. Summing object
sizes or comparing across runners is not a matched measurement.

**Decision.** Measure behavior, time and linked size against musl and the
prior candidate on both targets. Check alternate layouts and affected cases
before attributing a change to the code or discarding it as noise.

**Revisit if** a repeatable matched test with the same provider, inputs and
layout controls shows a retained win without an unexplained loss.

**Evidence.** [Benchmark method](../../benches/README.md),
[archive size fixtures](../../tests/archive/sizes.json), `d6c3a2a7`, `e6a8913e`,
[survey Arm 52665779262](https://github.com/mkusaka/velc/actions/runs/52665779262),
[x86-64 52667113702](https://github.com/mkusaka/velc/actions/runs/52667113702).
