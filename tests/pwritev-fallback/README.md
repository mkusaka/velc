# pwritev: native Linux compatibility fallback

```sh
tests/pwritev-fallback/check.sh target/velc
tests/pwritev-fallback/negative.sh
```

One C object is used for both static providers and for the same PIE under each
provider. Seven bounded scenarios check calls only on a freshly created
anonymous memfd, exact return/errno, stored bytes, and unchanged seek offset.

| Row | Native or controlled route |
| --- | --- |
| 0 | Genuine kernel pwritev2/RWF_NOAPPEND result; legacy fd query and write are trapped. |
| 1 | Inject ENOSYS; genuine old pwritev success, existing errno preserved. |
| 2 | Inject ENOSYS; genuine F_GETFL O_APPEND prevents old write. |
| 3 | Inject EOPNOTSUPP; genuine F_GETFL O_APPEND prevents old write. |
| 4 | Inject ENOSYS then F_GETFL EIO; translated -1 yields pinned EOPNOTSUPP. |
| 5 | Inject pwritev2 EIO; neither F_GETFL nor old pwritev allowed. |
| 6 | Inject EOPNOTSUPP; genuine non-append F_GETFL and old pwritev, offset -1 encoded as -2, yielding EINVAL. |

The fixture's own seccomp filter checks syscall descriptors, vector count,
offset words and NOAPPEND before returning any synthetic error. Mode 0 requires
a kernel that actually accepts RWF_NOAPPEND for this fixture. No simulated
success or skipped credit. The guard denies listed file-open/communication
operations, and the fixture opens no paths. No persistent storage retained.

The proof is only of the executable numeric/status decision, including -1 and
the O_APPEND bit. A mutant that disregards the failed F_GETFL sentinel must
fail before code generation. Actual syscall effects, buffer validity,
concurrent fd manipulation and cancellation are outside the proof.
