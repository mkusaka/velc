# 0146: Close the remaining entry-only safety gaps

**2027-01-01 · Adopted**

Prove the executing C paths with unchanged native code. On AArch64,
`scalbn[f]`, `ldexp[f]`, and `scalbln[f]` check the bounded exponent schedule,
including saturation from `long` to `int`. On both CPUs, `srand` checks the
32-bit wrapping seed-store operand, not subsequent shared state; `difftime`
checks the wrapping signed difference supplied to conversion; `l64a` checks
the store loop's encoded prefix through its NUL and a nonnull buffer return,
not concurrent publication. On x86-64, `fesetenv` selects the captured or
sentinel-default image. I34/U3 supplies an initialized read loan only for a
non-sentinel argument. No uninterpreted premise excludes those arguments.
The safety census is empty; `srand` also gains proved termination. No new
result verdict, FP rounding/flags/traps proof, or Arm environment proof.

| Trust | Why no applicable vstd specification |
|---|---|
| H3: `arm_scale_step32/64` | The register-only Arm `FMUL` observes FP state; vstd does not specify inline instruction execution or that state. |
| H4: `convert_elapsed` | vstd's Rust `as` cast relation does not specify the retained `SCVTF`/`CVTSI2SD` under the caller's FPCR/MXCSR. |
| H5: `install_fenv_image_x86` | vstd does not model the x87 and MXCSR state written by `FLDENV`/`LDMXCSR` from the readable image. |
| H6: `l64a_buffer_address` | vstd specifies atomic load/store but not `AtomicU8::as_ptr` on the first static cell; neither `ptr::from_ref` nor `slice::as_ptr` supplies that projection. |
| M11: `store_seed`, `store_digit` | vstd's relaxed stores do not return a store-operand receipt. The reviewed inlined boundaries perform the one store and return only its operand in ghost state. |

Review found the original receipts could survive a changed store argument.
The caller now consumes the receipt from the boundary that performs the
store. Both operand controls pass zero to that boundary; `l64a` still
checks the prefix and the skipped-terminator control separately.

Checked the latest Verus release `0.2026.12.27.fb52791` and upstream
`7ade77e070e831c5eeea3ce601da23b229a44777` for matching specifications.

| Check | AArch64 | x86-64 |
|---|---|---|
| Proof and Verus/rustc object equality | 53136931898 | 53136942008 |
| Focused refusals | 53136936684 (17/17) | 53137304910 (7/7) |
| Whole native objects versus baseline | 53136272213 | 53136471265 |
| Assembly audit | 53137290025 | 53136462220 |
| Native suites that call the entries | 53133763501 (math probe, clocks/texts gaps) | 53133769717 (RNG/fenv), 53133775095 (math edges, cpuclock, printable-long) |

Baseline: `61089ff16b9764250eea4076cffe87aa2a27e7c2b64165086bd10d150e3e469a`.
The wrong versions changed scale exponents/factors or truncated instead of
saturating, swapped times, changed the seed or store operand, skipped the
NUL or returned null, selected the wrong environment or returned wrong status.
Each was refused at its intended assertion or postcondition.

Failed trials: scaling trigger and source pin (53130519264, 53130529615),
C layout and changed loop code (53130525007, 53131195078), proof-only index
lint (53132228692, 53132235674), and missing linker inventory entries
(53136264540, 53136478059, 53137299799). Keep the original range loop.
`l64a` needed its original zipped loop for object equality (53132249432);
non-Copy fill and indexed borrow failed (53132923776, 53132936265), then so
did `ptr::from_ref` and `slice::as_ptr` (53133526807, 53133531204,
53134050853, 53134056621), and the first loop invariant (53134649807).
The captured environment spec initially emitted a stub (53132242407);
sharing a reference-taking adapter rescheduled `feupdateenv` (53132943181).
Keep that ordinary raw-pointer path and share only the instruction template.

Plain Cargo test 4/6 and global negatives ran (53135065793, 53137299799,
53137815875): Cargo is blocked by the shared `velc-ffi` float imports, and
the last negative run stopped at the unreviewed-source gate before controls.
Do not repin here. Rerun both after integration; focused passes do not
replace full CI or independent landing review.
