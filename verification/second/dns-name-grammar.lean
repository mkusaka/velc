-- Included after dns-name.lean, using the same translated slice semantics.
-- An encoded name ends at a root octet or a complete two-octet pointer.
-- A label prefixes that encoding with its length and that many uninterpreted
-- octets. This is the grammar of musl 1.2.6 dn_skipname, not dn_expand.
private inductive NameEnds (s : Slice U8) : Nat → Nat → Prop where
  | root {p} : s.val[p]? = some 0#u8 → NameEnds s p (p + 1)
  | pointer {p b} : s.val[p]? = some b → 192 ≤ b.val → p + 2 ≤ s.length →
      NameEnds s p (p + 2)
  | label {p e b} : s.val[p]? = some b → b ≠ 0#u8 → b.val < 192 →
      NameEnds s (p + b.val + 1) e → NameEnds s p e

private theorem absent {s : Slice U8} {p e : Nat} (h : s.val[p]? = none) :
    ¬NameEnds s p e := by
  intro accepted
  cases accepted <;> simp_all

private theorem root_iff {s : Slice U8} {p e : Nat} (h : s.val[p]? = some 0#u8) :
    NameEnds s p e ↔ e = p + 1 := by
  constructor
  · intro accepted
    cases accepted <;> simp_all
  · rintro rfl
    exact .root h

private theorem pointer_iff {s : Slice U8} {p e : Nat} {b : U8}
    (h : s.val[p]? = some b) (hi : 192 ≤ b.val) :
    NameEnds s p e ↔ p + 2 ≤ s.length ∧ e = p + 2 := by
  constructor
  · intro accepted
    cases accepted <;> simp_all <;> scalar_tac
  · rintro ⟨room, rfl⟩
    exact .pointer h hi room

private theorem label_iff {s : Slice U8} {p e : Nat} {b : U8}
    (h : s.val[p]? = some b) (hnz : b ≠ 0#u8) (hlo : b.val < 192) :
    NameEnds s p e ↔ NameEnds s (p + b.val + 1) e := by
  constructor
  · intro accepted
    cases accepted <;> simp_all; scalar_tac
  · exact .label h hnz hlo

private theorem grammar_fits {s : Slice U8} {p e : Nat} (h : NameEnds s p e) :
    p < e ∧ e ≤ s.length := by
  induction h with
  | @root p h =>
    have hp : p < s.length := by
      by_contra oob
      have no : s.val[p]? = none := List.getElem?_eq_none_iff.mpr (by simpa using oob)
      simp_all
    omega
  | pointer _ _ hr => omega
  | label _ _ _ _ ih => omega

private def Answers (s : Slice U8) (p : Usize) (r : Option Usize) : Prop :=
  ∀ e, NameEnds s p.val e ↔ some e = r.map (fun q => q.val)

private def GrammarStep (s : Slice U8) (p : Usize) : ControlFlow Usize (Option Usize) → Prop
  | .done r => Answers s p r
  | .cont q => Fits s p q ∧ ∀ e, NameEnds s p.val e ↔ NameEnds s q.val e

private theorem name_step_exact (s : Slice U8) (p : Usize) :
    wire_names.skip_loop.body s p ⦃ r => GrammarStep s p r ⦄ := by
  simp only [wire_names.skip_loop.body]
  split
  · rename_i hp
    simp [core.slice.Slice.get, lift]
    split
    · rename_i hbyte
      simp [GrammarStep, Answers, absent hbyte]
    · rename_i b hbyte
      split
      · rename_i hroot
        step as ⟨q, hq⟩
        have h : s.val[p.val]? = some 0#u8 := by simpa [hroot] using hbyte
        simp [GrammarStep, Answers, root_iff h, hq]
      · rename_i hnz
        split
        · rename_i hhigh
          have hi : 192 ≤ b.val := by scalar_tac
          step as ⟨fits, hf⟩
          split
          · step as ⟨q, hq⟩
            have room : p.val + 2 ≤ s.length := by simp_all
            simp [GrammarStep, Answers, pointer_iff hbyte hi, room, hq]
          · have no : ¬p.val + 2 ≤ s.length := by simp_all
            simp [GrammarStep, Answers, pointer_iff hbyte hi, no]
        · rename_i hlow
          have lo : b.val < 192 := by scalar_tac
          step as ⟨n, hn⟩
          step as ⟨fits, hf⟩
          split
          · step as ⟨q, hq⟩
            have next : q.val = p.val + b.val + 1 := by scalar_tac
            have room : q.val ≤ s.length := by simp_all
            have advances : p.val < q.val := by omega
            have meaning : ∀ e, NameEnds s p.val e ↔ NameEnds s q.val e := by
              intro e
              rw [next]
              exact label_iff hbyte hnz lo
            simpa [GrammarStep] using (show Fits s p q ∧ _ from ⟨⟨advances, room⟩, meaning⟩)
          · simp [GrammarStep, Answers, label_iff hbyte hnz lo]
            intro e he
            have hr := grammar_fits he
            simp_all
            omega
  · rename_i hp
    have h : s.val[p.val]? = none := List.getElem?_eq_none_iff.mpr (by scalar_tac)
    simp [GrammarStep, Answers, absent h]

theorem name_exact (s : Slice U8) (p : Usize) :
    wire_names.skip s p ⦃ r => Answers s p r ⦄ := by
  unfold wire_names.skip wire_names.skip_loop loop
  apply spec_bind (name_step_exact s p)
  intro flow meaning
  cases flow with
  | done r => simpa [GrammarStep] using meaning
  | cont q =>
    have hq : Fits s p q := meaning.1
    apply spec_mono (name_exact s q)
    intro r answer e
    exact (meaning.2 e).trans (answer e)
termination_by s.length - p.val
decreasing_by simp [Fits] at *; omega

#print axioms name_exact
