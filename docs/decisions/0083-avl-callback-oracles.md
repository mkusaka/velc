# 0083: Check the three AVL callback bridges natively

**2026-12-31 · Adopted**

Kani 0.69 cannot check initialization across an indirect function call.
Keep the native ABI and the shipped callback calls instead of replacing
these leaves with stubs. Snapshot the expected callback answer before
calling `Order::compare`; callback state is not its own result oracle.

The existing `caller_functions` check samples 20,000 input tapes. It
uses no-dereference callbacks to check forwarding and counts for two
address values and any i32 answer, a visit kind 0–3 and depth 0–96, and
both present and absent reclaim callbacks. `caller_order` samples
20,000 pairs of initialized u64 keys. Its comparator answers `-1`, `-2`
or `-i32::MAX` for less, zero for equal and the negated number for greater. No assertion models ownership or an
arbitrary caller's comparator.

The wrong versions swap the comparator's operands (existing), swap the
visit kind and depth, or omit the reclaim call. Each must produce the
named native check failure, not a build or replay error. The trusted
tree-right constructors return only erased values and are not checked
by these callback fixtures.

Replay `tests/contracts/run.py` on both CPUs for `avl/caller_functions`
and `avl/caller_order`, with and without `--wrong`, using the pinned
Verus release and built library. No verdict or shipped code changes.
