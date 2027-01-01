# 0176: Prove the thread attribute scope result

**2027-01-01 · Adopted**

POSIX permits an implementation to reject a valid contention scope it
does not support. On musl 1.2.6 the only supported scope is SYSTEM. The
getter writes SYSTEM to the actual destination and returns zero; the
setter returns zero for SYSTEM, ENOTSUP for PROCESS and EINVAL for an
unknown value. Neither operation consults or changes the attribute
storage. This proof says nothing about scheduling a new thread.

Check the actual getter store value and setter selector with independent
wrong versions. The prior Arm Kani comparison remains evidence; the
missing full rows are x86-64. The native pthread attribute fixture and
whole-object comparisons run on the combined result-E tip.
