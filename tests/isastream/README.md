# isastream Linux x86-64 reference behavior
The real implementation calls native fcntl(fd, F_GETFD) once. Only a failed
probe returns -1 with its errno; any successful probe returns 0 without
changing errno. Linux STREAMS is not provided. The compatibility stropts.h
declarations, numeric constants and public data layouts do not imply any
STREAMS ioctl support.

```sh
tests/isastream/check.sh target/velc
tests/isastream/negative.sh
```

Both statically linked providers and the unchanged PIE under each provider
receive the same C object. Real anonymous pipe, duplicate and closed
descriptors (only this fixture's descriptors), an invalid negative argument,
success with and without CLOEXEC, and a controlled errno result on a separate
owned descriptor are tested. The mandatory Linux x86-64 seccomp guard rejects
non-F_GETFD fcntl commands, ioctl, filesystem opens, and listed socket/network
operations; no actual terminal or external communication is involved.
The injected errno row is distinct from native kernel queries.

The proof covers the executed signed result classification, not kernel
descriptor validity or errno storage. Its zero-result mutant must be rejected
before an object is emitted. C/C++ SDK objects compare struct field offsets,
sizes, alignments, constants and compatible ioctl declarations in both orders.
