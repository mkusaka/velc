# 0250: Check the continuation cell at the tokenizer entries

**2027-01-02 · Adopted**

Bind `strsep` and `strtok_r` to the checked scanner and to the same pointer cell the C implementation uses. A non-null first argument bypasses the initial cell load, so the first `strtok_r` call needs no initialized saved pointer. A null saved pointer needs only a read of the initialized cell, and does not borrow the delimiter or string. Only a non-null selected input writes the continuation.

Allow shifted overlapping read views to borrow from one byte owner. The conditional writer is required only if the scan chooses an actual delimiter byte for replacement, and that one byte is the only string write. Keep the existing atomic implicit state of `strtok` outside this result claim. Check both skip policies, the stored continuation, and native parity and object identity before promotion. The first verifier trial rejected matching on a reference to the optional writer. State presence on the dereferenced tracked option, retaining the exact same slot and byte guarantees.

`strsep` has no `restrict`: `strsep(&p, (const char *)&p)` with a pointer whose low byte is zero is a legal call, and the two loans cannot both own the bytes of the cell. Keep its safety and result partial, with that reason in the proof map, and compare the call with musl in `tests/strings/token-frame.c`. `strtok_r` has `restrict`, so its full result stands.
