# 0193: Credit the pinned pthread destruction stubs

**2027-01-01 · Adopted**

The attribute destructors and `pthread_rwlock_destroy` return zero and
read or write no object bytes or errno in pinned musl. They have separately
named checked bodies and separately observable ELF addresses. This closes
the result and actual no-op disposition, not the caller's obligation to
stop using the object or any future lifetime soundness claim.

Change each live return to a failure and require its public postcondition
to fail. Compare defined native calls and distinct symbols. Do not credit
the neighboring void `cnd_destroy` from a constant integer result proof.
