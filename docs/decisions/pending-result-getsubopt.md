# Pending: Record the getsubopt result and writes

**2027-01-01 · Adopted**

Pinned musl 1.2.6 cuts at the first comma, advances the cursor past it
(or to the existing NUL), returns the first key matching the whole
option or its prefix immediately followed by '=', and sets the value
pointer to the part after '=' or null. No match returns -1. The running
C entry's contract already connects the first-key search and both
pointer outputs to the original bytes; only the first comma can change.
Key indices must fit the C `int` result. No errno frame is inferred.

I1 is the caller's live, stable key table and key strings, and the
writable option string and separate writable pointer slots. The output
slot need not be initialized. U3 erases the permissions and view. There
is no new executing code. Refuse a changed matching index and an actual
store of the start instead of the value pointer; compare the same C
consumer, including duplicate and empty keys, with pinned musl.
