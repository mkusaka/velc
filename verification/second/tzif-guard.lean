import TzifWord

open Aeneas Aeneas.Std Aeneas.Std.WP
open tzif_word

-- RFC 9636 uses four-octet and eight-octet big-endian words. The guard
-- must keep all their unsigned values, including an all-ones word.
theorem guard_four (a : U64) (h : a.val ≤ 4294967295) :
    r_guard 4#usize a ⦃ out => out = a ⦄ := by
  simp [r_guard, capacity]
  split
  · exfalso
    scalar_tac -- guard boundary control
  · simp

theorem guard_eight (a : U64) : r_guard 8#usize a ⦃ out => out = a ⦄ := by
  simp [r_guard]

-- Positional base-256 value, most significant octet first.
private def networkValue : List U8 → Nat
  | [] => 0
  | b :: rest => b.val * 256 ^ rest.length + networkValue rest

private theorem value_bound (bytes : List U8) : networkValue bytes < 256 ^ bytes.length := by
  induction bytes with
  | nil => simp [networkValue]
  | cons b rest ih =>
    have hb : b.val + 1 ≤ 256 := by scalar_tac
    calc
      networkValue (b :: rest) < (b.val + 1) * 256 ^ rest.length := by
        simp only [networkValue, Nat.add_mul, Nat.one_mul]
        omega
      _ ≤ 256 * 256 ^ rest.length := Nat.mul_le_mul_right _ hb
      _ = 256 ^ (b :: rest).length := by simp [Nat.pow_succ, Nat.mul_comm]

private theorem value_snoc (bytes : List U8) (b : U8) :
    networkValue (bytes ++ [b]) = 256 * networkValue bytes + b.val := by
  induction bytes with
  | nil => simp [networkValue]
  | cons x xs ih =>
    simp only [List.cons_append, List.length_append, List.length_singleton, networkValue,
      Nat.pow_succ, ih]
    ring

private def WordStep (word : Slice U8) (i : Usize) : ControlFlow (U64 × Usize) U64 → Prop
  | .cont (acc, j) => j.val = i.val + 1 ∧ j.val ≤ word.length ∧
      acc.val = networkValue (word.val.take j.val)
  | .done acc => acc.val = networkValue word.val

private theorem word_step (word : Slice U8) (acc : U64) (i : Usize) (size : word.length ≤ 8)
    (hacc : acc.val = networkValue (word.val.take i.val)) :
    read_be_loop.body word acc i ⦃ r => WordStep word i r ⦄ := by
  simp only [read_be_loop.body, lift]
  split
  · have hi : i.val < word.length := by scalar_tac
    have short : (word.val.take i.val).length ≤ 7 := by simp [List.length_take]; omega
    have limit : acc.val < 256^7 := by
      rw [hacc]
      exact Nat.lt_of_lt_of_le (value_bound _) (Nat.pow_le_pow_right (by decide) short)
    step as ⟨b, hb⟩
    step as ⟨scaled, hs⟩
    step as ⟨out, hout⟩
    step as ⟨j, hj⟩
    simp only [WordStep]
    refine ⟨hj, by omega, ?_⟩
    rw [hj, List.take_succ_eq_append_getElem hi, value_snoc, ← hacc, ← hb]
    scalar_tac -- byte significance control
  · have endOfWord : word.length ≤ i.val := by scalar_tac
    simp [WordStep, hacc, List.take_of_length_le endOfWord]

@[step]
private theorem word_loop (word : Slice U8) (acc : U64) (i : Usize) (size : word.length ≤ 8)
    (hacc : acc.val = networkValue (word.val.take i.val)) :
    read_be_loop word acc i ⦃ r => r.val = networkValue word.val ⦄ := by
  unfold read_be_loop loop
  apply spec_bind (word_step word acc i size hacc)
  intro flow meaning
  cases flow with
  | done out => simpa [WordStep] using meaning
  | cont next =>
    rcases next with ⟨a, j⟩
    obtain ⟨hj, _, hv⟩ := meaning
    exact word_loop word a j size hv
termination_by word.length - i.val
decreasing_by omega

@[step]
private theorem get_word (b : Slice U8) (start stop : Usize)
    (h : start.val ≤ stop.val) (endFits : stop.val ≤ b.length) :
    core.slice.Slice.get (core.slice.index.SliceIndexRangeUsizeSlice U8) b
      {start := start, «end» := stop} ⦃ o =>
        ∃ word, o = some word ∧ word.val = b.val.slice start.val stop.val ⦄ := by
  simp [core.slice.Slice.get, core.slice.index.SliceIndexRangeUsizeSlice.get,
    UScalar.le_equiv, h, endFits]

theorem decode_network_word (b : Slice U8) (offset n : Usize)
    (width : n = 4#usize ∨ n = 8#usize) (endFits : offset.val + n.val ≤ b.length) :
    read_be b offset n ⦃ out => out.val = networkValue ((b.val.drop offset.val).take n.val) ⦄ := by
  unfold read_be
  step as ⟨stop, hstop⟩
  step as ⟨o, word, heq, hword⟩
  have sliceEq : word.val = (b.val.drop offset.val).take n.val := by
    simp [hword, List.slice, hstop]
  have spanFits : offset.val + n.val ≤ b.val.length := endFits
  have exactSize : word.val.length = n.val := by
    rw [sliceEq]
    simp only [List.length_take, List.length_drop]
    omega
  have room : word.length ≤ 8 := by
    change word.val.length ≤ 8
    rw [exactSize]
    rcases width with four | eight <;> simp [*]
  have initial : (0#u64).val = networkValue (word.val.take (0#usize).val) := by
    simp [networkValue]
  simp only [heq]
  apply spec_bind (word_loop word 0#u64 0#usize room initial)
  intro a ha
  rcases width with four | eight
  · have capacity : a.val ≤ 4294967295 := by
      have bound := value_bound word.val
      rw [exactSize, four] at bound
      rw [ha]
      scalar_tac
    rw [four]
    apply spec_mono (guard_four a capacity)
    intro out e
    subst out
    simpa [sliceEq, four] using ha
  · rw [eight]
    apply spec_mono (guard_eight a)
    intro out e
    subst out
    simpa [sliceEq, eight] using ha

#print axioms guard_four
#print axioms guard_eight
#print axioms decode_network_word
