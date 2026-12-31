import DnsName

open Aeneas Aeneas.Std Aeneas.Std.WP
open dns_name

-- dn_skipname in musl 1.2.6 checks each forward name step against end.
-- Unlike the C pointers, the slice and cursor here are separate values.
@[step]
theorem name_octets (n p k : Usize) (h : p.val ≤ n.val) :
    wire_names.octets n p k ⦃ b => b = true ↔ p.val + k.val ≤ n.val ⦄ := by
  unfold wire_names.octets
  step as ⟨i⟩
  simp; scalar_tac

private def Fits (s : Slice U8) (p q : Usize) : Prop :=
  p.val < q.val ∧ q.val ≤ s.length

private def EndFits (s : Slice U8) (p : Usize) : Option Usize → Prop
  | none => True
  | some q => Fits s p q

private def StepFits (s : Slice U8) (p : Usize) : ControlFlow Usize (Option Usize) → Prop
  | .cont q => Fits s p q
  | .done r => EndFits s p r

-- The NUL body control removes an addition, leaving no bind for `step`.
set_option linter.unusedTactic false in
@[step]
theorem name_body_fits (s : Slice U8) (p : Usize) :
    wire_names.skip_loop.body s p ⦃ r => StepFits s p r ⦄ := by
  simp only [wire_names.skip_loop.body]
  split
  · simp [core.slice.Slice.get, lift]
    split
    · simp [StepFits, EndFits]
    · split
      · try step as ⟨q⟩
        simp [StepFits, EndFits, Fits]; scalar_tac
      · split
        · step as ⟨ok⟩
          split
          · step as ⟨q⟩
            simp [StepFits, EndFits, Fits]; scalar_tac
          · simp [StepFits, EndFits]
        · step as ⟨n⟩
          step as ⟨ok⟩
          split
          · step as ⟨q⟩
            simp [StepFits, Fits]; scalar_tac
          · simp [StepFits, EndFits]
  · simp [StepFits, EndFits]

theorem name_skip_fits (s : Slice U8) (p : Usize) :
    wire_names.skip s p ⦃ r => EndFits s p r ⦄ := by
  unfold wire_names.skip wire_names.skip_loop
  unfold loop
  apply spec_bind (name_body_fits s p)
  intro flow hflow
  cases flow with
  | done r => simpa [StepFits] using hflow
  | cont q =>
    have hq : Fits s p q := hflow
    apply spec_mono (name_skip_fits s q)
    intro out hout
    cases out with
    | none => simp [EndFits]
    | some e =>
      simp [EndFits, Fits] at hout ⊢
      have hpq := hq.1
      exact ⟨by omega, hout.2⟩
termination_by s.length - p.val
decreasing_by simp [Fits] at *; omega

#print axioms name_octets
#print axioms name_body_fits
#print axioms name_skip_fits
