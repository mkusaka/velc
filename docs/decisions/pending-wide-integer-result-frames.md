# Pending: Frame the six wide integer conversion entries

**2027-01-02 · Trial**

The six LP64 entries share a scan, but keep distinct C definitions and native sections. Prove the result, the actual end pointer written to a non-null slot, and the errno write at the existing entries. The wide source is initialized through NUL and readable even for an invalid base, since pinned musl skips wide whitespace before checking the base. A non-null `restrict` end slot is a separate writable pointer; it need not be initialized. No exclusive TLS cell is borrowed on success. The proved end address names the original wide cell, including the original base on no conversion. The x86-64 projection retains the low byte of a negative `wchar_t`; AArch64 uses unsigned words. A projected zero terminates the digit scan even before a real wide NUL.

I1/U3 attach the storage and erased rights; A9/E14/E16 or A9/E15 attach the proved errno write to native TLS. Preserve the scanner's measured loops; do not claim Verus proved termination through the trusted errno leaves. Keep native code and entry ownership unchanged. Run the pinned guarded differential and the source-editing `tests/wintparse/negative.sh`; wrong wide whitespace, no-conversion offset, overflow and end/value/errno mutations must reach the corresponding proof obligations.
