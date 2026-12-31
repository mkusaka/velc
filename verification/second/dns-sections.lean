-- Included with the exact name and word contracts. The section grammar
-- specifies what consumes bytes, without giving an algorithm to find them.
private def EntryEnds (s : Slice U8) (question : Bool) (p e : Nat) : Prop :=
  ∃ root, NameEnds s p root ∧ e ≤ s.length ∧
    if question then e = root + 4
    else ∃ len, WordAt s (root + 8) len ∧ e = root + 10 + len

private inductive SectionEnds (s : Slice U8) (question : Bool) : Nat → Nat → Nat → Prop where
  | zero {p} : SectionEnds s question p 0 p
  | add {p q n e} : EntryEnds s question p q → SectionEnds s question q n e →
      SectionEnds s question p (n + 1) e

private theorem section_zero : SectionEnds s question p 0 e ↔ e = p := by
  constructor
  · intro h; cases h; rfl
  · rintro rfl; exact .zero

private theorem section_next (hn : 0 < n) : SectionEnds s question p n e ↔
    ∃ q, EntryEnds s question p q ∧ SectionEnds s question q (n-1) e := by
  cases n with
  | zero => omega
  | succ k =>
    constructor
    · intro h; cases h with | add hq he => exact ⟨_, hq, by simpa using he⟩
    · rintro ⟨q, hq, he⟩; exact .add hq (by simpa using he)

private def SectionStep (s : Slice U8) (question : Bool) (p : Usize) (i count : U32) :
    ControlFlow (Usize × U32) (Option Usize) → Prop
  | .done none => i.val < count.val ∧ ∀ e, ¬EntryEnds s question p.val e
  | .done (some e) => count.val ≤ i.val ∧ e = p
  | .cont (q, j) => i.val < count.val ∧ j.val = i.val + 1 ∧
      ∀ e, EntryEnds s question p.val e ↔ e = q.val

private theorem section_body (s : Slice U8) (question : Bool) (p : Usize) (i count : U32) :
    wire_records.skip_loop.body s question count p i ⦃ r => SectionStep s question p i count r ⦄ := by
  unfold wire_records.skip_loop.body
  split
  · rename_i hi
    apply spec_bind (name_exact s p)
    intro endpoint hn
    cases endpoint with
    | none => simpa [SectionStep, EntryEnds, Answers] using And.intro hi hn
    | some n =>
      have names : ∀ e, NameEnds s p.val e ↔ e = n.val := fun e => by simpa [Answers] using hn e
      have entry (e : Nat) : EntryEnds s question p.val e ↔ e ≤ s.length ∧
          (if question then e = n.val + 4 else ∃ len, WordAt s (n.val + 8) len ∧ e = n.val + 10 + len) := by
        simp [EntryEnds, names]
      simp only
      step as ⟨data, hd⟩
      cases data with
      | none =>
        simp [SectionStep, hi, entry]
        intro e he
        cases question with
        | false =>
          rintro ⟨w, hw, rfl⟩
          have h := (hd (n.val + 10)).mp ⟨by simp, by omega⟩
          simp at h
        | true =>
          intro eq
          have h := (hd e).mp ⟨by simpa using eq, he⟩
          simp at h
      | some data =>
        have start : data.val = n.val + (if question then 4 else 10) ∧ data.val ≤ s.length :=
          (hd data.val).mpr (by simp)
        simp only
        split
        · rename_i hquestion
          step as ⟨j, hj⟩
          have exact_entry (e : Nat) : EntryEnds s question p.val e ↔ e = data.val := by
            rw [entry, if_pos hquestion]
            simp [hquestion] at start
            omega
          simpa [SectionStep, hi, hj] using exact_entry -- question step control
        · rename_i hr
          have data_val : data.val = n.val + 10 := by simpa [hr] using start.1
          step as ⟨length_at, hat⟩
          have at_val : length_at.val = n.val + 8 := by scalar_tac
          step as ⟨length, hl⟩
          cases length with
          | none =>
            simp [SectionStep, hi, entry, hr]
            rintro e he ⟨w, hword, _⟩
            have h := (hl w).mp (by simpa [at_val] using hword)
            simp at h
          | some length =>
            have word (w : Nat) : WordAt s (n.val + 8) w ↔ w = length.val := by
              simpa [at_val] using hl w
            simp only
            step as ⟨stop, hs⟩
            cases stop with
            | none =>
              simp [SectionStep, hi, entry, hr, word]
              intro e he hej
              have h := (hs e).mp ⟨by simpa [data_val] using hej, he⟩
              simp at h
            | some stop =>
              step as ⟨j, hj⟩
              have ends : stop.val = data.val + length.val ∧ stop.val ≤ s.length :=
                (hs stop.val).mpr (by simp)
              have exact_entry (e : Nat) : EntryEnds s question p.val e ↔ e = stop.val := by
                simp [entry, hr, word]
                omega
              simpa [SectionStep, hi, hj] using exact_entry
  · simp [SectionStep]; scalar_tac

private def SectionAnswer (s : Slice U8) (question : Bool) (p n : Nat) (r : Option Usize) : Prop :=
  ∀ e, SectionEnds s question p n e ↔ some e = r.map (fun q => q.val)

private theorem section_loop (s : Slice U8) (question : Bool) (p : Usize) (i count : U32) :
    wire_records.skip_loop s question count p i ⦃ r =>
      SectionAnswer s question p.val (count.val - i.val) r ⦄ := by
  unfold wire_records.skip_loop loop
  apply spec_bind (section_body s question p i count)
  intro flow hf
  cases flow with
  | done r =>
    cases r with
    | none =>
      obtain ⟨hi, empty⟩ := hf
      have positive : 0 < count.val - i.val := by omega
      simp [SectionAnswer, section_next positive, empty]
    | some q =>
      obtain ⟨hi, rfl⟩ := hf
      have zero : count.val - i.val = 0 := by omega
      simp [SectionAnswer, zero, section_zero, eq_comm]
  | cont state =>
    obtain ⟨q, j⟩ := state
    obtain ⟨hi, hj, next⟩ := hf
    have positive : 0 < count.val - i.val := by omega
    have rest : count.val - i.val - 1 = count.val - j.val := by omega
    apply spec_mono (section_loop s question q j count)
    intro result h
    simpa [SectionAnswer, section_next positive, next, rest] using h
termination_by count.val - i.val
decreasing_by omega

theorem section_exact (s : Slice U8) (question : Bool) (p : Usize) (count : U32) :
    wire_records.skip s p question count ⦃ r => SectionAnswer s question p.val count.val r ⦄ := by
  simpa [wire_records.skip] using section_loop s question p 0#u32 count

#print axioms section_exact
