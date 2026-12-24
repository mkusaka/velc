# S93R reverse hostent source-only candidate

Base: 40162611c59de10b7adfebd474867155e2db1f88. Pinned musl reference:
9fa28ece75d8a2191de7c5bb53bed224c5947417, gethostbyaddr_r.c SHA-256
ce66581caf6e8ed8e081491531cf39c0fb511baef7bfec5119e15e8df306f079.
The pinned archive and DSO each define strong default-visible FUNC. GNU/BSD
declaration gating matches the reference. This is not a verified artifact.

Positive fixture scope is static only on a caller-owned, read-only synthetic
hosts fixture. Missing hosts and other read misses do not get numeric fallback
in this candidate. Velc returns EBADMSG/NO_RECOVERY for local miss, while
musl can use a PTR response and falls back to textual addresses after no
answer. A hard velc local I/O error returns errno; upstream may ignore local
failure and continue through resolver behavior. No system hosts lookup or
public getnameinfo behavior is changed. The fixture treats unexpected resolver
invocation as a failure; it does not simulate a useful DNS response.

Proof obligations cover executable exact family/width, layout offsets,
strict top capacity, and the final name+NUL fit. Assumptions outside proof
are C-owned extent, caller alignment/initialization contracts, actual raw
writes, file scanning and effects. Run fixture and mutation only after this
new isolated candidate is approved for a real build.
