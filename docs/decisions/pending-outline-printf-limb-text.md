# Try sharing printf decimal limb conversion

**2027-01-02 · Trial in progress**

Use one out-of-line copy of `limb_text` for the FILE fragments and for
batched buffer output. Keep its exact nine-digit contract, decimal
rounding and sink state. No new trust or proof obligation is intended.

Measure actual `printf` and `snprintf` links; an unwind record and caller
setup can offset the code saving. Measure short and long decimal fields
because the call is made once per emitted limb, not just on rare input.
