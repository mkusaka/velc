# Balance the native default bounded checks across CI jobs

Base: step 130. Keep the unsharded native commands for local and work
runs. Run the CI default in two x86-64 and three AArch64 jobs. Each job
runs the proof and all applicable wrong versions of its harnesses, with
the same Kani, targets, options and assertion checks as before.

Weights are rounded-up seconds per harness, with its wrong versions and
reported Cargo build time included. Use same-target artifacts: default
x86-64 [53282972935](https://github.com/mkusaka/velc/actions/runs/53282972935)
and AArch64 [53282985827](https://github.com/mkusaka/velc/actions/runs/53282985827),
supplemented by the [Arm shared-control run](https://github.com/mkusaka/velc/actions/runs/53287662971)
and upcoming [x86-64](https://github.com/mkusaka/velc/actions/runs/53292205418)
and [Arm](https://github.com/mkusaka/velc/actions/runs/53292740410) results.
These seconds estimate balance, not wall time. Put the heaviest remaining
harness on the lightest shard, breaking ties by name and shard number.
Unmeasured harnesses get five seconds per proof or control. Schedule the
heaviest groups first within a shard, including their wrong versions.

The CI gate checks all successful shard receipts against the live catalog,
including target-specific control indices. It rejects a missing shard,
a duplicate, a missing harness or a missing control. Run the gate's
negative self-test with `python3 verification/bounded_shards.py --self-test`.
The same `passed` job preserves the previous reuse and prose skip rules.

Before, the reference bounded jobs took 28m22s on x86-64 and 54m39s on
AArch64. Sharding alone at 9b634b41 brought x86-64 to 14m59s, but the
first completed Arm shard still took 25m01s. Compare wall time of the
slowest shard, not the sum of proof times or the workflow time.

On Arm, the initialization-checked filesystem and timer runs can reuse
identically gated dependencies in a cache separate from unmodified ones.
A wrong version that edits a dependency still has an isolated target.
The `fchown` proof checks the same arbitrary procfd name byte with one
decimal remainder instead of computing all digits. Its native call,
25 reachable byte positions, assertion and existing wrong version stay
unchanged. Native measurements of these adjustments are pending.
Extra runners and repeated tool setup trade additional runner time for
lower critical-path latency. Rebalance from fresh logs if a shard grows.
No runtime source, ABI, proof scope or trust assumption changes.
