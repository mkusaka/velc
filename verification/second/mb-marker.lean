import SecondMarker
import Std.Tactic.BVDecide

open Aeneas Aeneas.Std
open second_marker

-- A pending conversion word has its sign bit set (musl 1.2.6 mbrtowc.c).
-- This checks the marker on velc's own representation, not equality of the
-- other bits with musl's mbstate_t representation.
theorem packed_marker (p : Pending) :
    ∃ w, pack p = .ok w ∧ w.bv.getLsbD 31 = true := by
  simp only [pack, tag, length_tag]
  repeat' split
  all_goals
    refine ⟨_, rfl, ?_⟩
    first | rfl | simp only [UScalar.bv_or, BitVec.getLsbD_or] <;> rfl

#print axioms packed_marker
