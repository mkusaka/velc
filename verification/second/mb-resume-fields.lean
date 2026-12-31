-- POSIX allows a conversion to resume with the same state object. On the
-- live representation's domain, neither a continuation count nor the first
-- restricted suffix class may change during the save/restore round trip.
private theorem high_field (v a m : U32) (fit : v.bv &&& 0xffff8000#32 = 0#32)
    (mask : 0xffff8000#32 &&& m.bv = m.bv) : (a ||| v) &&& m = a &&& m := by
  have hv : v.bv &&& m.bv = 0#32 := calc
    _ = (v.bv &&& 0xffff8000#32) &&& m.bv := by rw [BitVec.and_assoc, mask]
    _ = 0#32 := by rw [fit, BitVec.zero_and]
  apply UScalar.eq_of_val_eq
  exact congrArg BitVec.toNat (by
    change (a.bv ||| v.bv) &&& m.bv = a.bv &&& m.bv
    rw [BitVec.and_or_distrib_right, hv, BitVec.or_zero])

private theorem low_field (v a : U32) (fit : v.bv &&& 0xffff8000#32 = 0#32)
    (mask : a.bv &&& 0x7fff#32 = 0#32) : (a ||| v) &&& 0x7fff#u32 = v := by
  have keep : v.bv &&& 0x7fff#32 = v.bv := calc
    _ = (v.bv &&& 0x7fff#32) ||| (v.bv &&& 0xffff8000#32) := by rw [fit, BitVec.or_zero]
    _ = v.bv := by rw [← BitVec.and_or_distrib_left]; exact BitVec.and_allOnes
  apply UScalar.eq_of_val_eq
  exact congrArg BitVec.toNat (by
    change (a.bv ||| v.bv) &&& 0x7fff#32 = v.bv
    rw [BitVec.and_or_distrib_right, mask, BitVec.zero_or, keep])

private theorem high_nat (a v m : Nat) (fit : v &&& 0xffff8000 = 0)
    (mask : 0xffff8000 &&& m = m) : (a ||| v) &&& m = a &&& m := by
  have hv : v &&& m = 0 := calc
    _ = (v &&& 0xffff8000) &&& m := by rw [Nat.and_assoc, mask]
    _ = 0 := by rw [fit, Nat.zero_and]
  rw [Nat.and_or_distrib_right, hv, Nat.or_zero]

private theorem tags : tag 0#u8 = .ok 0xc0000000#u32 ∧ tag 1#u8 = .ok 0xb0000000#u32 ∧
    tag 2#u8 = .ok 0xd0000000#u32 ∧ tag 3#u8 = .ok 0xb8000000#u32 ∧ tag 4#u8 = .ok 0xd8000000#u32 :=
  ⟨rfl, rfl, rfl, rfl, rfl⟩

theorem resume_pending (p : Pending) (fit : p.v.bv &&& 0xffff8000#32 = 0#32)
    (length : 1 ≤ p.left.val ∧ p.left.val ≤ 3) (kind : p.«class».val ≤ 4) :
    (do let w ← pack p; unpack w) = .ok p := by -- state fields control
  obtain ⟨w, hw, marker⟩ := packed_value p
  have saved : (do let z ← pack p; unpack z) = unpack w := by simp [hw]
  have active : ¬w < 0x80000000#u32 := Nat.not_lt.mpr marker
  rw [saved]
  simp only [unpack, lift, if_neg active]
  obtain ⟨v, l, c⟩ := p
  change v.bv &&& 0xffff8000#32 = 0#32 at fit
  change 1 ≤ l.val ∧ l.val ≤ 3 at length
  change c.val ≤ 4 at kind
  have lengths : l = 1#u8 ∨ l = 2#u8 ∨ l = 3#u8 := by
    obtain h | h | h : l.val = 1 ∨ l.val = 2 ∨ l.val = 3 := by omega
    · exact Or.inl (UScalar.eq_of_val_eq h)
    · exact Or.inr (Or.inl (UScalar.eq_of_val_eq h))
    · exact Or.inr (Or.inr (UScalar.eq_of_val_eq h))
  have classes : c = 0#u8 ∨ c = 1#u8 ∨ c = 2#u8 ∨ c = 3#u8 ∨ c = 4#u8 := by
    obtain h | h | h | h | h : c.val = 0 ∨ c.val = 1 ∨ c.val = 2 ∨ c.val = 3 ∨ c.val = 4 := by omega
    · exact Or.inl (UScalar.eq_of_val_eq h)
    · exact Or.inr (Or.inl (UScalar.eq_of_val_eq h))
    · exact Or.inr (Or.inr (Or.inl (UScalar.eq_of_val_eq h)))
    · exact Or.inr (Or.inr (Or.inr (Or.inl (UScalar.eq_of_val_eq h))))
    · exact Or.inr (Or.inr (Or.inr (Or.inr (UScalar.eq_of_val_eq h))))
  have high_part (a m : U32) := high_field v a m fit
  have low_part (a : U32) := low_field v a fit
  have fit_nat : v.val &&& 0xffff8000 = 0 := congrArg BitVec.toNat fit
  have high_nat_part (a m : Nat) := high_nat a v.val m fit_nat
  rcases lengths with rfl | rfl | rfl <;> rcases classes with rfl | rfl | rfl | rfl | rfl
  all_goals
    simp [pack, tags.1, tags.2.1, tags.2.2.1, tags.2.2.2.1, tags.2.2.2.2, length_tag, lift] at hw
    subst w
    simp (disch := decide) [high_part, low_part, high_nat_part]
  all_goals try rfl

#print axioms resume_pending
