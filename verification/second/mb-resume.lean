-- Included after mb-marker.lean. C11 mbrtowc can resume a partial conversion
-- using the same mbstate_t. Velc's packing is private, so compare logical
-- state on both sides of the round trip, not its bytes with musl's state.

-- The live prefix may use at most 15 payload bits. Packing preserves
-- those bits independent of the continuation length and class.
theorem packed_payload (p : Pending) (fit : p.v.bv &&& 0xffff8000#32 = 0#32) :
    ∃ w, pack p = .ok w ∧ w.bv &&& 0x7fff#32 = p.v.bv := by
  simp only [pack, tag, length_tag]
  repeat' split
  all_goals simp [lift] <;> bv_decide -- payload control

#print axioms packed_payload
