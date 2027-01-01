# Keep integration checks separate from entry proof evidence

**2027-01-01 · Trial**

The x86-64 work runner executed the plain Cargo nextest command from test
4/6 and `verification/negative.sh` (53135065793, 53137299799,
53137815875). Neither command passed. The last Cargo run still reports the
shared float-module import errors in the plain `velc-ffi` build; the lane
responsible for those files owns the fix. The last negative run stopped at
the unreviewed-source gate, before compiling the global controls. Keep the
review pins untouched and rerun both on the integration commit.

The focused Verus jobs (Arm 53136931898, x86-64 53136942008) and focused
controls (Arm 53136936684, x86-64 53137304910) passed independently of the
full integration gates. They do not replace either blocked command.
