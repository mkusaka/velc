import RegexCount.Funs

open Aeneas Aeneas.Std Aeneas.Std.WP
open regex_count

-- POSIX repetition counts and musl 1.2.6 parse_dup_count / parse_dup:
-- read a plain decimal prefix, distinguishing missing from zero, and
-- reject the first prefix whose mathematical value exceeds RE_DUP_MAX.
private def expected (p : Nat) (n : Option Nat) : List U8 → Option (Option Int × Nat)
  | [] => some (n.map Int.ofNat, p)
  | b :: rest =>
    if 48 ≤ b.val ∧ b.val ≤ 57 then
      let magnitude := 10 * n.getD 0 + (b.val - 48)
      if magnitude ≤ 255 then expected (p + 1) (some magnitude) rest else none
    else some (n.map Int.ofNat, p)

private def unsigned (n : Option U32) : Option Nat := n.map (fun x => x.val)
private def bounded (n : Option U32) : Prop := (unsigned n).getD 0 ≤ 255

private def answer (wanted : Option (Option Int × Nat)) :
    core.result.Result (Option I32 × Usize) I32 → Prop
  | .Ok (n, p) => wanted = some (n.map (fun x => x.val), p.val)
  | .Err e => wanted = none ∧ e.val = 10

private theorem read_byte (s : Slice U8) (p : Usize) :
    byte_at s p = .ok (s.val[p.val]?.getD 0#u8) := by
  have get : core.slice.Slice.get (core.slice.index.SliceIndexUsizeSlice U8) s p = .ok s.val[p.val]? := rfl
  rw [byte_at, get]
  cases s.val[p.val]? <;> simp [core.option.OptionShared0T.copied]

@[step]
private theorem add_digit (m d : U32) (hm : m.val ≤ 255) (hd : d.val < 10) :
    accum m d ⦃ r => unsigned r = if 10 * m.val + d.val ≤ 255 then some (10 * m.val + d.val) else none ⦄ := by
  unfold accum
  step as ⟨t, ht⟩
  step as ⟨x, hx⟩
  split <;> simp [unsigned] <;> scalar_tac -- count limit control

private theorem previous (n : Option U32) :
    (core.option.Option.unwrap_or n 0#u32).val = (unsigned n).getD 0 := by cases n <;> rfl

private theorem mapped (n : Option U32) :
    core.option.Option.map count.closure.Insts.CoreOpsFunctionFnOnceTupleU32I32 n () =
      .ok (n.map (UScalar.hcast .I32)) := by
  cases n <;> simp [count.closure.Insts.CoreOpsFunctionFnOnceTupleU32I32,
    count.closure.Insts.CoreOpsFunctionFnOnceTupleU32I32.call_once]

private theorem mapped_value (n : Option U32) (fit : bounded n) :
    (n.map (UScalar.hcast .I32)).map (fun x => x.val) = (unsigned n).map Int.ofNat := by
  cases n with
  | none => rfl
  | some x =>
    have h : x.val ≤ IScalar.max .I32 := by simp [bounded, unsigned] at fit; scalar_tac
    have eq := (spec_ok _).mp (UScalar.hcast_inBounds_spec .I32 x h)
    simp only [unsigned, Option.map_some, eq]
    rfl

private def step_answer (s : Slice U8) (p : Usize) (n : Option U32) :
    ControlFlow (Usize × Option U32) (core.result.Result (Option I32 × Usize) I32) → Prop
  | .done r => answer (expected p.val (unsigned n) (s.val.drop p.val)) r
  | .cont (q, next) => bounded next ∧ s.length - q.val < s.length - p.val ∧
      expected q.val (unsigned next) (s.val.drop q.val) = expected p.val (unsigned n) (s.val.drop p.val)

private theorem count_body_exact (s : Slice U8) (p : Usize) (n : Option U32) (fit : bounded n) :
    count_loop.body s p n ⦃ r => step_answer s p n r ⦄ := by
  unfold count_loop.body
  rw [read_byte]
  cases entry : s.val[p.val]? with
  | none =>
    have at_end : s.val.length ≤ p.val := List.getElem?_eq_none_iff.mp entry
    have drop := List.drop_eq_nil_of_le at_end
    simp [mapped, mapped_value n fit, step_answer, answer, drop, expected]
  | some b =>
    have in_range : p.val < s.val.length := by
      by_contra h
      have empty : s.val[p.val]? = none := List.getElem?_eq_none_iff.mpr (by omega)
      rw [empty] at entry
      contradiction
    have front : s.val.drop p.val = b :: s.val.drop (p.val+1) := by
      rw [List.getElem?_eq_getElem in_range, Option.some.injEq] at entry
      rw [List.drop_eq_getElem_cons in_range, entry]
    simp only [Option.getD_some, bind_ok]
    split
    · rename_i lo
      split
      · rename_i hi
        simp only [lift, bind_ok]
        step as ⟨d, hd⟩
        have m_fit : (core.option.Option.unwrap_or n 0#u32).val ≤ 255 := by rw [previous]; exact fit
        step as ⟨o, ho⟩
        let want := 10 * (unsigned n).getD 0 + (b.val - 48)
        have intent (r : Option U32) (hr : r = o) :
            unsigned r = if want ≤ 255 then some want else none := by
          rw [hr]
          simpa [want, previous, hd] using ho
        have can_read : p.val < s.length := in_range
        have dec : 48 ≤ b.val ∧ b.val ≤ 57 := by scalar_tac
        cases o with
        | none =>
          have over : ¬want ≤ 255 := by
            have h := intent none rfl
            by_contra good
            simp [good, unsigned] at h
          simp only [core.option.Option.ok_or, bind_ok]
          step as ⟨cf, hcf⟩
          rw [hcf]
          have model : expected p.val (unsigned n) (s.val.drop p.val) = none := by
            rw [front, expected, ite_eq_left dec]
            exact ite_eq_right over
          simp [core.result.Result.Insts.CoreOpsTry_traitFromResidualResult.from_residual,
            core.convert.FromSame.from, step_answer, answer, model, BADBR]
        | some x =>
          have eq : x.val = want := by
            have h := intent (some x) rfl
            split at h <;> simp_all [unsigned]
          have limit : want ≤ 255 := by
            have h := intent (some x) rfl
            by_contra bad
            simp [bad, unsigned] at h
          simp only [core.option.Option.ok_or, bind_ok]
          step as ⟨cf, hcf⟩
          rw [hcf]
          step as ⟨q, hq⟩
          have shift : q.val = p.val + 1 := by scalar_tac
          have next_fit : bounded (some x) := by simpa [bounded, unsigned, eq] using limit
          have falls : s.length - q.val < s.length - p.val := by omega
          have model : expected p.val (unsigned n) (s.val.drop p.val) =
              expected (p.val + 1) (some want) (s.val.drop (p.val + 1)) := by
            rw [front, expected, ite_eq_left dec]
            exact ite_eq_left limit
          have value : unsigned (some x) = some want := by simp [unsigned, eq]
          simp only [step_answer]
          refine ⟨next_fit, falls, ?_⟩
          rw [model, shift, value]
      · have no : ¬(48 ≤ b.val ∧ b.val ≤ 57) := by scalar_tac -- digit range control
        simp [mapped, mapped_value n fit, step_answer, answer, front, expected, no]
    · have no : ¬(48 ≤ b.val ∧ b.val ≤ 57) := by scalar_tac
      simp [mapped, mapped_value n fit, step_answer, answer, front, expected, no]

private theorem loop_exact (s : Slice U8) (p : Usize) (n : Option U32) (fit : bounded n) :
    count_loop s p n ⦃ r => answer (expected p.val (unsigned n) (s.val.drop p.val)) r ⦄ := by
  unfold count_loop loop
  apply spec_bind (count_body_exact s p n fit)
  intro flow hf
  cases flow with
  | done r => simpa [step_answer] using hf
  | cont state =>
    obtain ⟨q, next⟩ := state
    obtain ⟨fit_next, falls, same⟩ := hf
    apply spec_mono (loop_exact s q next fit_next)
    intro r hr
    simpa only [same] using hr
termination_by s.length - p.val
decreasing_by exact falls

theorem count_exact (s : Slice U8) (p : Usize) :
    count s p ⦃ r => answer (expected p.val none (s.val.drop p.val)) r ⦄ := by
  simpa [count, unsigned] using loop_exact s p none (by simp [bounded, unsigned])

#print axioms count_exact
