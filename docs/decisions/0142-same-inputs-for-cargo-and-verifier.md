# 0142: Run the same math and imported-contract inputs in the native checks

**2027-01-01 · Adopted**

Step 115's standalone build already supplied `velc_math`, but the Cargo
manifest only supplied `velc_base`. Give Cargo the real math library and
keep the float-cast specification import in ghost mode. Cargo and the
release build now share the same representation functions, without a stub
or another trust boundary. The default Linux `make test` command runs the
same Cargo nextest checks as the failed shard. `source tools/env.sh` followed
by `cargo check --locked --offline --all-targets` is a compile-only preflight.

The global negative run stopped after the binary64 table control, at its
first isolated decomposition case. Both isolated cases now copy the SSE
helper and import the real representation functions. They still require
the intended proof diagnostic and no object. Run `bash verification/negative.sh`
on the prepared x86-64 Linux tree to exercise these fixtures before pushing;
the expected review inventory must be current. The work run can use a
candidate pin in its disposable checkout. That is not approval of the pins.

The imported-entry regressions were not mount errors. File-level edit rows
lost the enclosing macro because they have no function name. After rebuilding
the changed dependency, require the proof refusal at the consuming unit's
`defined!` invocation for that exact edited macro. The fixture accepts that
line and rejects a neighboring invocation for a different macro. Neither an
unrelated verifier error nor an error in the changed dependency counts.
