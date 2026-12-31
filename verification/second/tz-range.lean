module
public import TzNumber.Types
@[expose] public section
open Aeneas Aeneas.Std

-- Model the missing core call using RangeBounds::contains. An exhausted
-- inclusive range supplies [start, start); do not change the comparisons
-- or assume laws of an arbitrary PartialOrd implementation.
def core.ops.range.RangeInclusive.contains {Idx U : Type _}
    (_ : core.cmp.PartialOrd Idx Idx) (lo : core.cmp.PartialOrd Idx U)
    (hi : core.cmp.PartialOrd U Idx) (r : core.ops.range.RangeInclusive Idx)
    (item : U) : Result Bool := do
  let lower ← lo.le r.start item
  if lower then
    if r.exhausted then hi.lt item r.start else hi.le item r.«end»
  else pure false
