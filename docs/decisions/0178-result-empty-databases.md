# 0178: Credit the pinned legacy database dispositions

**2027-01-01 · Adopted**

The native musl 1.2.6 fixtures distinguish these calls from DNS, actual
shadow database access, host identification, password locking and Ethernet
address parsing. The five legacy network getters and `getspent` return
null, `gethostid`/`lckpwdf`/`ulckpwdf` return zero, and the three unsupported
Ethernet entries return -1. Their checked constant bodies do not use the
caller pointers, write outputs, or change errno. They need no new premise.

Credit only these value-returning bodies. The void legacy entries still
have no whole-effect contract. Mutate each executing constant and require a
public postcondition failure. Native fixtures independently check errors,
untouched outputs and distinct entries on the combined result-G tip.
