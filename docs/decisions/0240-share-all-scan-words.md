# 0240: Do not outline special-word scanning for every source

**2027-01-02 · Trial, not adopted**

`real::lex` inlines separate `spell` loops for infinity and NaN. After
checking the same first letter, call one cold slice loop per concrete
source. This keeps the same reads and final-byte lookahead, without
changing the integer and real conversion kernels.

Native LAND 127 run `53228195944` saved 984/992 bytes in the x86-64
`fscanf` root, but added 128/120 bytes to `sscanf`, in default/alternate
order. Data and BSS sizes were unchanged. The standalone `strtod` and
`strtold` links were byte-identical. String infinity lost 8.51%/7.49%
(over 1 ns both layouts), with A/A upper quartiles 1.0077/1.0133; the NaN
row also lost over both limits. Arm local Verus verified 125 scan items
and produced the same object as rustc; proof success does not qualify the
size or speed trade. No runtime or proof change from this trial ships.

Keep the string path. Test FILE-only sharing separately, measuring both
ordinary and special words in buffered input as well as string controls.
