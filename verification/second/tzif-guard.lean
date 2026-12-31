import TzifWord

open Aeneas Aeneas.Std
open tzif_word

-- RFC 9636 uses four-octet and eight-octet big-endian words. The guard
-- must keep all their unsigned values, including an all-ones word.
theorem guard_four (a : U64) (h : a.val ≤ 4294967295) :
    r_guard 4#usize a ⦃ out => out = a ⦄ := by
  simp [r_guard, capacity, lift]
  scalar_tac

theorem guard_eight (a : U64) : r_guard 8#usize a ⦃ out => out = a ⦄ := by
  simp [r_guard]

#print axioms guard_four
#print axioms guard_eight
