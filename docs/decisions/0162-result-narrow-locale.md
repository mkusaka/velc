# 0162: State the C results of the narrow locale aliases

**2027-01-01 · Adopted**

The pinned musl narrow `_l` predicates and case conversions call their
non-locale forms and do not inspect the locale. On the defined C domain
of EOF or an unsigned-char value, the result is the same ASCII class
answer or case conversion in both built-in locale profiles. The 14
strong `__…_l` bodies already prove those results. No new premise or
runtime code is needed for the weak names: the native ELF gate binds each
weak name to its proved entry in the archive and applicable DSOs, not
merely to a similar source spelling.

The forward controls replace the actual character operand with zero;
the strong body's exact result must fail. The native fixture calls every
public alias over EOF and the full unsigned-char domain with both C and
C.UTF-8 locale handles. The native gate also rejects a swapped weak
definition in a copied archive. Check both targets on the result-B tip.
