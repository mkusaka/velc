# 0269: Keep the separate narrow decimal scanf fallback

**2027-01-02 · Trial not adopted**

Route the x86-64 binary32/64 scanner's decimal fallback through the
binary80 ring. Interpret the retained integer and tail ordering before
narrow rounding, rather than casting a rounded long double. Keep normal
admission, suppressed-assignment policy, flags and hexadecimal handling.

The first x86-64 variant (53257369084) removed the separate scanner ratio
closure. `fscanf` and `sscanf` saved 1,657/1,664 file-backed bytes in the
default/alternate layouts. The revised variant deferred source slicing to
the fallback and reused the checked guard-width policy. Its native pair
(53258278783) saved 1,353/1,360 bytes in both scanner roots and grew
`strtold` by 152 bytes in each layout; BSS and musl sizes were unchanged.

The x86-64 candidate passed its narrow scanner differential, public text
checks and saved `scanf`/`strtod` corpus replay. Scoped verification passed
on x86-64 (53257376828 and 53258284516); AArch64 53257742108 verified the
first variant. The in-memory source map preserved all 3,314 verdict classes,
but the generic call edge attributed M111 to nine existing x86-64 narrow
public text entries. Do not weaken conservative attribution to hide it.
A rational model (273,376 rows) detected a wrong tail marker, but it did
not establish that the executing ring produced the intended cut.

Reject on native timing independently of the attribution change. In the
revised pair, 42/112 rows failed the frequent/rare gate, including 22 losses
beyond both prior limits. `sscanf` exponent rows lost up to 12.72%/20.074 ns;
`strtod` positive rows lost up to 10.55%/6.647 ns. All four long-decimal
`fscanf` rows lost 2.4–3.9% to musl despite the rare-case exception.
No AArch64 size or timing qualification was attempted. No runtime changes
ship from this trial. A different engine must preserve separate text
attribution and avoid parsing the same retained decimal twice.
