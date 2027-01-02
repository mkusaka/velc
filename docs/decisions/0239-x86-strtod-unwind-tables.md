# 0239: Measure generated x86 numeric unwind data separately

**2027-01-02 · Trial, not adopted**

Compile only the x86-64 `strtod` unit with `-Cforce-unwind-tables=no`.
This measures the compiler's tables separately from the written x87 CFI.
The x86 core and Arm builder already use that flag. The pinned musl
build disables compiler unwind and asynchronous unwind tables.

Native LAND 127 run `53232574151`: both `fscanf` and `sscanf` layouts
saved 1,704 bytes of unwind, with equal executable, data and BSS sizes.
`strtod` and `strtold` saved 912 and 864 bytes per layout. Linked `strtod`
`.text` matched byte for byte. The object fell from 63 to 13 frame
records, and the measured timings passed the joint speed threshold.

Do not adopt this from size and timing alone. The preliminary stripped
object comparison differed, and the normalized object/frame audit
`53234057805` did not qualify. Changing generated frame coverage can
also affect DWARF stack walks through these functions. Any retry must
characterize that behavior, preserve the written CFI, and reproduce
the shipped archive in the existing Verus/rustc and native test gates.
No build setting or check is changed by this record.
