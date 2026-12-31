import SecondMarker

open Aeneas Aeneas.Std
open second_marker

-- A pending conversion word has its sign bit set (musl 1.2.6 mbrtowc.c).
-- This checks the marker on velc's own representation, not equality of the
-- other bits with musl's mbstate_t representation.
theorem packed_marker (p : Pending) :
    ∃ w, pack p = .ok w ∧ w.bv.getLsbD 31 = true := by
  simp only [pack, tag, length_tag]
  repeat' split
  all_goals simp [lift]

-- Numeric form used by the decoder, which compares the word against 2^31.
theorem packed_value (p : Pending) :
    ∃ w, pack p = .ok w ∧ 0x80000000 ≤ w.val := by
  obtain ⟨w, hw, marker⟩ := packed_marker p
  have high : w.bv.msb = true := marker
  exact ⟨w, hw, BitVec.toNat_ge_of_msb_true high⟩

-- The remaining six bits are a decimal-free radix-64 digit. Both machine
-- wraps are inactive while the existing prefix is at most 24 bits.
theorem push_value (v : U32) (c : U8) (h : c.val / 64 = 2) :
    push v c ⦃ r => v.val ≤ 16777215 → r.val = 64 * v.val + c.val % 64 ⦄ := by
  simp only [push, lift]
  step as ⟨d⟩
  have hsize : U32.size = 4294967296 := by simp [U32.size, U32.numBits]
  simp [hsize]
  omega

#print axioms packed_marker
#print axioms packed_value
#print axioms push_value
