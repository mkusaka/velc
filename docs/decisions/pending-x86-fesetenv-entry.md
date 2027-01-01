# Check selection of the captured or default x86 environment

**2027-01-01 · Trial**

The x86-64 `fesetenv` entry takes the read loan of a valid captured image
only on the non-default path. `FE_DFL_ENV` uses a local default without
borrowing from the sentinel. I34 and U3 apply only to the x86 entry file;
the Arm C and Rust implementations retain their existing signature and gap.
The H5 body uses the original `FLDENV` and `LDMXCSR` and relates the reported
image to the operand, without proving hardware state or trap behavior.

Selecting the default for a captured input or returning the wrong status
must fail the applicable postcondition. `tests/fenv/smoke.c` calls the entry
with a captured environment and `FE_DFL_ENV`. The comparison baseline is
`61089ff16b9764250eea4076cffe87aa2a27e7c2b64165086bd10d150e3e469a`.

The first x86-64 proof build (53132242407) emitted a public ghost-spec panic
stub in `velc_bytes`. Capture validity now remains private to that module;
the exported entry precondition still states it through the closed predicate.
The next object pair (53132943181) found that sharing the reference-taking
bridge rescheduled code in `feupdateenv`. The two paths now share only the
instruction template, preserving the ordinary path's raw pointer flow.
