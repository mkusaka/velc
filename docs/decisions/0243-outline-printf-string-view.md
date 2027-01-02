# 0243: Keep the printf string view inline

**2027-01-02 · Trial, not adopted**

Try sharing `stdio::word` between the sequential and positional `%s`
paths instead of inlining both copies. The same pointer contract, NULL
substitution, precision limit and output operations remain in place.
This concerns the string view, not the larger shared decimal renderer.

In a native AArch64 build of the refreshed LAND-127 work base, both
printf links grew. The default link added 108 executable bytes and saved
16 read-only bytes, a net increase of 92. The alternate link added 112
executable bytes without another section change. Unwind, writable data
and BSS sizes did not change. Both links ran the same witness. Keep the
inline body; a source-level shared helper is not a link-size saving.

The x86 comparison is `53235104714`; refreshed interleaved gates were
`53238654404` (x86 passed) and `53238655223` (Arm did not qualify).
No runtime or proof change ships here.
Next isolate code duplicated in format grammar or emission, instead of
moving the required read of every `%s` behind another call.
