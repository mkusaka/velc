-- Included after mb-marker.lean. C11 mbrtowc can resume a partial conversion
-- using the same mbstate_t. Velc's packing is private, so compare logical
-- state on both sides of the round trip, not its bytes with musl's state.

-- The live prefix may use at most 15 payload bits. Packing preserves
-- those bits independent of the continuation length and class.
theorem packed_payload (p : Pending) (fit : p.v.bv &&& 0xffff8000#32 = 0#32) :
    ∃ w, pack p = .ok w ∧ w.bv &&& 0x7fff#32 = p.v.bv := by -- pack payload control
  have keep : p.v.bv &&& 0x7fff#32 = p.v.bv := calc
    _ = (p.v.bv &&& 0x7fff#32) ||| (p.v.bv &&& 0xffff8000#32) := by rw [fit, BitVec.or_zero]
    _ = p.v.bv := by
      rw [← BitVec.and_or_distrib_left]
      exact BitVec.and_allOnes
  simp only [pack, tag, length_tag]
  repeat' split
  all_goals simp [lift, BitVec.and_or_distrib_right, keep]

theorem unpacked_payload (w : U32) :
    ∃ p, unpack w = .ok p ∧ p.v.bv = w.bv &&& 0x7fff#32 := by
  simp only [unpack, lift, Result.bind_tc_ok]
  repeat' (first | split | simp only [Result.bind_tc_ok])
  all_goals exact ⟨_, rfl, rfl⟩ -- unpack mask control

theorem resume_payload (p : Pending) (fit : p.v.bv &&& 0xffff8000#32 = 0#32) :
    ∃ w q, pack p = .ok w ∧ unpack w = .ok q ∧ q.v = p.v := by
  obtain ⟨w, hp, hw⟩ := packed_payload p fit
  obtain ⟨q, hu, hq⟩ := unpacked_payload w
  exact ⟨w, q, hp, hu, UScalar.eq_of_val_eq (congrArg BitVec.toNat (hq.trans hw))⟩

#print axioms packed_payload
#print axioms unpacked_payload
#print axioms resume_payload
