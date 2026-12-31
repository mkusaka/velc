-- Included after dns-name-grammar.lean in the same extracted module.
-- RFC 1035 and musl 1.2.6 ns_skiprr: RDLENGTH is an unsigned network word.
private def WordAt (s : Slice U8) (p w : Nat) : Prop :=
  ∃ hi lo, s.val[p]? = some hi ∧ s.val[p+1]? = some lo ∧ w = 256 * hi.val + lo.val

private def Extent (want limit : Nat) (out : Option Usize) : Prop :=
  ∀ e, (e = want ∧ e ≤ limit) ↔ some e = out.map (fun q => q.val)

@[step]
private theorem read_network_pair (a b : U8) :
    wire.decode16 a b ⦃ r => r.val = 256 * a.val + b.val ⦄ := by
  unfold wire.decode16
  step as ⟨a32⟩
  step as ⟨hi⟩
  step as ⟨b32⟩
  step as ⟨r⟩
  scalar_tac -- word significance control

private theorem word_at_fits {s : Slice U8} {p w : Nat} (h : WordAt s p w) :
    p + 2 ≤ s.length := by
  obtain ⟨_, lo, _, hlo, _⟩ := h
  by_contra no
  have absent : s.val[p+1]? = none := List.getElem?_eq_none_iff.mpr (by scalar_tac)
  rw [absent] at hlo
  contradiction

@[step]
private theorem read_length (s : Slice U8) (p : Usize) :
    wire_records.get16 s p ⦃ r => ∀ w, WordAt s p.val w ↔ some w = r.map (fun x => x.val) ⦄ := by
  simp only [wire_records.get16]
  split
  · simp only [spec_ok]
    intro w
    simp only [Option.map_none, reduceCtorEq, iff_false]
    exact fun h => by have fits := word_at_fits h; scalar_tac
  · step as ⟨cap⟩
    split
    · simp only [spec_ok]
      intro w
      simp only [Option.map_none, reduceCtorEq, iff_false]
      exact fun h => by have fits := word_at_fits h; scalar_tac
    · have room : p.val + 2 ≤ s.length := by scalar_tac
      have h0 : p.val < s.val.length := by scalar_tac
      have h1 : p.val + 1 < s.val.length := by scalar_tac
      have get_at (idx : Usize) (h : idx.val < s.val.length) :
          core.slice.Slice.get (core.slice.index.SliceIndexUsizeSlice U8) s idx =
            .ok (some s.val[idx.val]) := by
        change Result.ok s.val[idx.val]? = _
        rw [List.getElem?_eq_getElem h]
      simp only [get_at p h0, lift]
      step as ⟨q, hq⟩
      have q_val : q.val = p.val + 1 := by scalar_tac
      have fits_q : q.val < s.val.length := by omega
      simp only [get_at q fits_q, q_val]
      step as ⟨n, hn⟩
      change ∀ w, WordAt s p.val w ↔ some w = some (UScalar.cast .U16 n).val
      have exact_word : (UScalar.cast .U16 n).val = 256 * s.val[p.val].val + s.val[p.val+1].val := by
        scalar_tac
      simp only [WordAt, List.getElem?_eq_getElem h0, List.getElem?_eq_getElem h1,
        Option.some.injEq, exact_word]
      intro w
      constructor
      · rintro ⟨a, b, rfl, rfl, h⟩
        exact h
      · intro h
        exact ⟨_, _, rfl, rfl, h⟩

@[step]
private theorem advance_exact (p n limit : Usize) :
    wire_records.advance p n limit ⦃ out => Extent (p.val + n.val) limit.val out ⦄ := by
  unfold wire_records.advance
  split
  · simp [Extent]; scalar_tac
  · step as ⟨room⟩
    split
    · simp [Extent]; scalar_tac
    · step as ⟨q⟩
      simp [Extent]; scalar_tac

@[step]
private theorem header_extent (p limit : Usize) (question : Bool) :
    wire_records.record_start p question limit ⦃ out =>
      Extent (p.val + if question then 4 else 10) limit.val out ⦄ := by
  cases question
  · simpa [wire_records.record_start, wire_records.header_len, lift] using
      advance_exact p 10#usize limit
  · simpa [wire_records.record_start, wire_records.header_len, lift] using
      advance_exact p 4#usize limit

@[step]
private theorem payload_extent (p limit : Usize) (n : U16) :
    wire_records.next_record p n limit ⦃ out => Extent (p.val + n.val) limit.val out ⦄ := by
  unfold wire_records.next_record
  step as ⟨size, hs⟩
  have val : size.val = n.val := by scalar_tac
  simpa [val] using advance_exact p size limit

#print axioms read_network_pair
#print axioms read_length
#print axioms advance_exact
#print axioms header_extent
#print axioms payload_extent
