import TzNumber.Funs

open Aeneas Aeneas.Std Aeneas.Std.WP
open tz_number

-- musl 1.2.6 getint consumes the maximal decimal prefix and accumulates
-- in unsigned 32-bit arithmetic. The relation does not apply C int casting
-- or interpret TZ separators or field bounds.
private def IsDigit (b : U8) : Prop := 48 ≤ b.val ∧ b.val ≤ 57

inductive ReadsNumber (s : Slice U8) : Nat → Nat → Nat → Nat → Prop where
  | eof {p v} : s.length ≤ p → ReadsNumber s p v p v
  | stop {p v b} : s.val[p]? = some b → ¬IsDigit b → ReadsNumber s p v p v
  | next {p v b q w} : s.val[p]? = some b → IsDigit b →
      ReadsNumber s (p + 1) ((10 * v + (b.val - 48)) % 4294967296) q w →
      ReadsNumber s p v q w

@[step]
theorem ascii_digit (b : U8) : digit b ⦃ r => r = true ↔ IsDigit b ⦄ := by
  unfold digit core.ops.range.RangeInclusive.new core.ops.range.RangeInclusive.contains
  simp [IsDigit, core.cmp.impls.PartialOrdU8.le]
  split <;> simp_all <;> scalar_tac

def NumberStep (s : Slice U8) (p : Usize) (v : U64) :
    ControlFlow (Usize × U64) (Usize × U64) → Prop
  | .done (q, w) => ReadsNumber s p.val v.val q.val w.val ∧ w.val < 4294967296
  | .cont (q, w) => q.val = p.val + 1 ∧ w.val < 4294967296 ∧
      ∃ b, s.val[p.val]? = some b ∧ IsDigit b ∧
        w.val = (10 * v.val + (b.val - 48)) % 4294967296

-- The radix control retains a bounded accumulator but changes its value.
private theorem number_step (s : Slice U8) (p : Usize) (v : U64) (hv : v.val < 4294967296) :
    number_loop.body s p v ⦃ flow => NumberStep s p v flow ⦄ := by
  simp only [number_loop.body]
  split
  · rename_i hp
    step as ⟨b, hb⟩
    have hbyte : s.val[p.val]? = some b := by
      rw [hb]; exact List.getElem?_eq_getElem (by scalar_tac)
    step as ⟨test, htest⟩
    split
    · rename_i yes
      have hd := htest.mp yes
      rcases hd with ⟨lo, hi⟩
      step as ⟨delta⟩
      step as ⟨d⟩
      step as ⟨ten⟩
      step as ⟨sum⟩
      step as ⟨w⟩
      step as ⟨q⟩
      change q.val = p.val + 1 ∧ w.val < 4294967296 ∧ _
      refine ⟨?_, ?_, b, hbyte, ⟨lo, hi⟩, ?_⟩ <;> scalar_tac -- radix control
    · rename_i no
      simpa [NumberStep] using And.intro (ReadsNumber.stop (v := v.val) hbyte (fun hd => no (htest.mpr hd))) hv
  · rename_i past
    have hp : s.length ≤ p.val := by scalar_tac
    simpa [NumberStep] using And.intro (ReadsNumber.eof (v := v.val) hp) hv

private theorem number_prefix (s : Slice U8) (p : Usize) (v : U64) (hv : v.val < 4294967296) :
    number_loop s p v ⦃ r => ReadsNumber s p.val v.val r.1.val r.2.val ∧ r.2.val < 4294967296 ⦄ := by
  unfold number_loop loop
  apply spec_bind (number_step s p v hv)
  intro flow hf
  cases flow with
  | done r => simpa [NumberStep] using hf
  | cont state =>
    obtain ⟨q, w⟩ := state
    obtain ⟨hq, hw, b, hb, hd, he⟩ := hf
    have room : p.val < s.length := by
      by_contra outside
      have none : s.val[p.val]? = none := List.getElem?_eq_none_iff.mpr (by simpa using outside)
      simp_all
    apply spec_mono (number_prefix s q w hw)
    intro out ho
    exact ⟨.next hb hd (by simpa [hq, he] using ho.1), ho.2⟩
termination_by s.length - p.val
decreasing_by omega

theorem exact_tz_number (s : Slice U8) (p : Usize) :
    number s p ⦃ r => ReadsNumber s p.val 0 r.1.val r.2.val.toNat ∧ 0 ≤ r.2.val ⦄ := by
  unfold number
  apply spec_bind (number_prefix s p 0#u64 (by decide))
  rintro ⟨q, w⟩ ⟨hw, hrange⟩
  change w.val < 4294967296 at hrange
  have fits : w.val ≤ IScalar.max .I64 := by scalar_tac
  apply spec_bind (UScalar.hcast_inBounds_spec .I64 w fits)
  intro r signed
  simpa [signed] using hw

#print axioms ascii_digit
#print axioms exact_tz_number
