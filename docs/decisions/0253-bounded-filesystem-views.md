# 0253: Check native filesystem view and directory-descriptor results

**2027-01-02 · Adopted**

`statvfs` and `fstatvfs` execute their shipped native statfs route. Start
with arbitrary caller storage, check the zeroed kernel scratch object and
supply an arbitrary kernel image. Compare every output word against musl's
LP64 conversion, including sign extension of the low fsid, the default
fragment size, type narrowing and cleared reserved words. Errors leave the
caller frame untouched.

`fchdir` compares the direct request, the EBADF-only F_GETFD probe and the
procfd fallback against musl. Check that the common procfd builder gets the
correct descriptor and that its buffer and bytes are passed unchanged to
chdir. The acyclic routes have at most three requests; no retry count is
assumed. Native filesystem, buffer ownership and procfd availability are
boundary premises, not outcomes established by these checks.
