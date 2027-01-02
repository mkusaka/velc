# 0251: Check native stdio adapter results

**2027-01-02 · Adopted**

Start with stdio: the live step-127 map leaves several small delegates and
unlocked metadata operations unchecked. Avoid treating a model of an
uncontended stream lock or a fixed-size buffer as a full result.

Check `getw` and `putw` against musl's one-native-int read or write. Model
all reachable item counts (zero or one) and any signed int. Observe the
original errno at each delegate and include both preservation and an
arbitrary errno change from user stream callbacks. `setvbuf` changes no
errno; refuse a wrapper that clears it. Check `setbuf`, `setbuffer`,
`setlinebuf` and `_flushlbf` at their
shared stdio boundaries. Compare the exact stream, pointer, mode and size,
including NULL. Caller pointer validity, interposition and the delegated
stream operation remain at the C boundary. These harnesses do not test
underlying I/O, locking or the global stream list.

`__freadptr`, `__fpurge` and `__fseterr` use an address-only model of all
well-formed stream cursor states. These entries inspect or update cursor
metadata but do not read buffer bytes. This avoids a fixed allocation or
input-length restriction. Count `fpurge` separately only after the native
ELF gate confirms its identity with `__fpurge`. Do not claim `__freadptrinc`:
velc saturates the advance at unread length, whereas musl adds the supplied
increment directly.
