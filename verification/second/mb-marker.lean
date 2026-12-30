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
    simp only [lift, bind_tc_ok]
    refine ⟨_, rfl, ?_⟩
    first | rfl | simp only [UScalar.bv_or, BitVec.getLsbD_or] <;> rfl

-- Numeric form used by the decoder, which compares the word against 2^31.
theorem packed_value (p : Pending) :
    ∃ w, pack p = .ok w ∧ 0x80000000 ≤ w.val := by
  obtain ⟨w, hw, marker⟩ := packed_marker p
  have high : w.bv.msb = true := marker
  exact ⟨w, hw, BitVec.toNat_ge_of_msb_true high⟩

#print axioms packed_marker
#print axioms packed_value
