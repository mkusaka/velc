# 0293: Keep the resolver's existing canonical and domain copies

**2027-01-02 · Trial not adopted**

The `getaddrinfo` attribution (53268130481 and 53271794568) showed
five sites for the same canonical-name copy but no standalone
`set_text` symbol. Outline the copy while preserving its proved bytes,
terminator and untouched tail. The x86-64 links (53301709129) grew
88 B per layout (48 text, 40 read-only/unwind) and gained a 59 B
copy body. Arm (53301722962) saved 92 text bytes per layout, with a
76 B copy body. Both unit proofs 53301716152/53301728793, assembly
53302216681/53302222772 and wrong-terminator controls
53302259155/53302266630 passed. Source-map rows did not change.

Next try bounded slice copies in the canonical setter and search-domain
join, with the same terminator, separator and framing contracts. The
combined revision met all named proofs, but only reported 215 items
against the existing 218-item floor (53302692086). Its linked build
retained `panic_fmt` under `from_dns_search` (53302686364).

The checked setter-only prefix won no bytes: every section bucket in
both layouts matched the base on x86-64 53303906310 and Arm
53303920685. Both verifies (53303900242/53303912528) passed with the
same proof floor. Restore the original setter. For the join, separate
end bounds and exact copy-window proofs, and use checked windows rather
than splitting under an erased precondition. Both verifies
53304873441/53304886715 passed. All 3,314 proof-map rows were identical.
X86-64 assembly 53305181543 and wrong-dot control 53305190686 passed;
the Arm equivalents were dispatched but not inspected.

The checked join grew x86-64 `getaddrinfo` by 176 text bytes per layout
(53304879984); Arm saved 64/68 text bytes in default/alternate layouts
(53304892727). No other measured section buckets or pinned musl sizes
changed. All native link witnesses in these attribution jobs passed.
Do not keep architecture-specific copy implementations for these small
Arm savings and a larger x86-64 loss. No paired timing or broader
behavior qualification is claimed. No runtime, harness or assurance
change ships.
