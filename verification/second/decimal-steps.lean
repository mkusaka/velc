import DecimalSteps

open Aeneas Aeneas.Std
open decimal_steps

-- decfloat in musl 1.2.6 counts digits on either side of the radix point
-- and retains whether a discarded digit was nonzero. These are local
-- transitions of velc's coefficient scanners, not a rounding theorem.
theorem after_radix (f : I64) (radix : Bool) :
    lexer_fraction_digit f radix ⦃ out =>
      out.val = if radix then Int.bmod (f.val + 1) (2^64) else f.val ⦄ := by
  cases radix <;> simp [lexer_fraction_digit, lift]

theorem kept_digit (n limit : Usize) (h : n.val < limit.val) :
    lexer_keep_digit n limit ⦃ out => out.val = n.val + 1 ∧ out.val ≤ limit.val ⦄ := by
  unfold lexer_keep_digit
  step as ⟨out⟩
  scalar_tac

theorem dropped_digit (n : I64) (sticky : Bool) (digit : U32) (kept limit cursor : Usize) :
    lexer_drop_digit n sticky digit kept limit cursor ⦃ out =>
      out.1.val = Int.bmod (n.val + 1) (2^64) ∧
      out.2 = (if digit = 0#u32 then sticky else true) ⦄ := by
  by_cases zero : digit = 0#u32 <;> cases sticky <;> simp [lexer_drop_digit, lift, zero]

#print axioms after_radix
#print axioms kept_digit
#print axioms dropped_digit
