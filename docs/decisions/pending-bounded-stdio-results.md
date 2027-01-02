# Check native stdio adapter results

**2027-01-02 · Result checks**

Start with stdio: the live step-127 map leaves several small delegates and
unlocked metadata operations unchecked. Avoid treating a model of an
uncontended stream lock or a fixed-size buffer as a full result.

Check `getw` and `putw` against musl's one-native-int read or write. Model
all reachable item counts (zero or one), any signed int and either errno
outcome. Check `setbuf`, `setbuffer`, `setlinebuf` and `_flushlbf` at their
shared stdio boundaries. Compare the exact stream, pointer, mode and size,
including NULL. Caller pointer validity, interposition and the delegated
stream operation remain at the C boundary. These harnesses do not test
underlying I/O, locking or the global stream list.
