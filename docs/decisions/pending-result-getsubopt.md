# Pending: Keep getsubopt partial for overlapping keys

**2027-01-01 · Full result refused**

Pinned musl 1.2.6 cuts at the first comma, advances the cursor past it
(or to the existing NUL), returns the first key matching the whole
option or its prefix immediately followed by '=', and sets the value
pointer to the part after '=' or null. No match returns -1. The running
C entry's contract already connects the first-key search and both
pointer outputs to the original bytes; only the first comma can change.
Key indices must fit the C `int` result. No errno frame is inferred.

The existing I1 model lends the writable option string and read-only
keys separately; U3 erases their permissions and view. It cannot model
a key pointing into the option string: a key that points at its start may
observe the newly split NUL. Do not add a non-overlap requirement to C or
award a full result from the narrower contract. The postcondition
controls still check the actual matching index and value store for the
modeled calls; native parity includes a key sharing the mutated string.
There is no runtime change.
