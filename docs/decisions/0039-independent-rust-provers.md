# 0039: Independent Rust provers

**2026-12-31 · Adopted with refusals**

Verus checks the shipped Rust, but cannot check its own encoding or tell us if
its contract describes the wrong behavior. Check the same Rust again with an
independently written contract. Keep the extra proof and tool outside the library.

**Decision:** use Prusti/Viper for annotated Rust and Aeneas/Lean for the
independent kernel. Prefer a checked theorem to a successful extraction.
No third proof backend is required by this decision.

## What we tried

On a four-core Ubuntu 24.04 runner, the trial attempted setup at pinned
revisions. Where it reached a subset check, it used a `no_std` function with a
borrowed byte slice, indexing, a length-driven loop and `u8::wrapping_add`.
No raw pointers.
No size cap or unrolling was set. This probe says nothing about raw pointers,
full-core support or functional correctness. Times below are cold phase times.

| Tool | License | Build or subset result | Cost observed |
|---|---|---|---|
| Prusti | MPL-2.0 for upstream Prusti code | Pinned distribution ran the full probe; Viper refused `<=` in place of `<` at the slice boundary | 14 s setup; 4 s good, 3 s wrong |
| Aeneas | Apache-2.0 | Pinned package includes matching Charon; translated the probe and its wrapping operation to Lean. A missing type was rejected before extraction. | 5 s setup; 30 s extraction; Lean costs pending |
| hax | Apache-2.0 | Pinned CLI translated the same probe via Charon and Aeneas; same missing-type control. No separate Lean frontend on this route. | 1 s setup; 47 s extraction including tool downloads |
| Flux | MIT | Pinned distribution ran; after explicitly enabling checking it rejected the good slice index with the trial's library configuration. The first run without `enabled = true` did not check anything. | 9 s setup in first run; subset not yet established |
| Creusot | LGPL-2.1-or-later | Pinned installer compiled and started provisioning Why3; its opam switch needed additional GTK development packages. No successful end-to-end measurement. | 97 s to setup failure on second attempt |
| RefinedRust | Mixed: frontend notices include MIT and MPL-2.0; Rocq mostly BSD-3-Clause | Cold Nix provisioning reached the build and hit an absent build-user group. Retrying in single-user mode. No subset result at selection. | 67 s to first setup failure |
| Gillian-Rust | Its own top-level license is unestablished; the separate Gillian opam dependency is BSD-3-Clause | Rust frontend and OCaml backend built. No measured result on this project subset. | 428 s cold setup in first successful run |

Prusti passed the only deductive subset control at selection. Aeneas provides
an independent frontend and a different proof-checking kernel from SMT; the
package and source-generated Lean make the boundary visible. hax's Lean route
uses the same translator, so it would not diversify that proof and cost more in
this trial. We did not time hax/F* or assume that it behaves like hax/Lean.

The others would be worth retrying if they check the same good subset and
refuse a semantic mutant with a reproducible setup inside the CI budget. For
Gillian-Rust, establish licensing for its own code before distributing anything.
Revisit the Aeneas choice if we cannot replay proofs from a cold verified install
or if external Rust models make the parser contracts depend on new axioms.

The retained check proves only `velc-mb::two` and `three`, using the UTF-8
rules of musl 1.2.6 `src/multibyte/internal.c` and `mbrtowc.c`, with the C11
§7.29.6.3.2 and POSIX `mbrtowc` context. It does not prove the caller's memory,
packed state, locale dispatch, errno or C ABI. The source extractor and
Prusti/Viper remain trusted development tools. Lean extraction is not proof.

Evidence: the trial recipes remain at commits `3a942923`, `01f2b01a`, `35b5c71d`;
public Actions [52848946038](https://github.com/mkusaka/velc/actions/runs/52848946038)
and [52849481608](https://github.com/mkusaka/velc/actions/runs/52849481608).
Source identity smoke: [52850188597](https://github.com/mkusaka/velc/actions/runs/52850188597).
Leaf proof and four refused controls: commit `6ccd4741`, Actions
[52850961673](https://github.com/mkusaka/velc/actions/runs/52850961673), 74.407 s cold.
