# 0108: Keep round histories out of barrier mutation queries

**2026-12-31 · Adopted**

**2026-12-31 · Trial**

Step 102's x86-64 sweep at `--rlimit 50` refused 722 of 723 wrong versions
in nine units. The store of `limit` instead of `leaving` in `register`
exhausted the solver rather than failing a proof obligation
([52926543948](https://github.com/mkusaka/velc/actions/runs/52926543948)).
[52928709915](https://github.com/mkusaka/velc/actions/runs/52928709915)
profiled the wrong store: the adjacent-state quantifier in `history.rs`
accounted for 28,489 of 33,394 user-level instantiations (85%). The x86-64
metered baseline also saw exhaustion while checking the wrong `entering`
store order and the reversed shared departure branch, even though both
ultimately reported a proof failure
([52928727869](https://github.com/mkusaka/velc/actions/runs/52928727869)).

Keep the history predicate hidden in the client of the round step lemmas.
Those lemmas still require and preserve it; the caller needs the explicit
facts from `settled` and the individual transition contracts, not the
adjacent-state quantifier over all earlier transitions. This changes the
SMT search in `register` and `depart`, not the write, contract, mutation
or resource budget.

Use the pinned verifier's function counters to measure every original
control on both targets. One Verus resource unit is 3,000,000 Z3 resource
counts for this pin. The reported sum for a function is an upper bound on
any one of its queries; a Rust ownership refusal before SMT has no solver
cost. A timeout is not a refusal. On x86-64 all 85 controls of the unit were
refused without exhaustion, the most expensive at 2.898 of 50 units
(52929523201); the baseline had needed all 50 for three. Both CPUs verified,
and the objects of the unit and of its dependencies stayed the same
(52929584256). No new runtime behavior or progress claim
is intended; [0089](0089-barrier-destroy-progress.md) still sets the scope.
