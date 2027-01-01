# 0180: Credit by-value legacy IPv4 class results

**2027-01-01 · Adopted**

The three checked entries use a single native `struct in_addr` word on
both supported ABIs. Pinned musl `inet_lnaof` and `inet_netof` select the
host and network parts of that raw word, without an implicit conversion of
byte order. `inet_makeaddr` chooses a shift from the unsigned network value
and ORs the shifted word with the host word without masking the latter.
The entries use no pointer loan, parser or shared conversion buffer.

Swap the two live inputs to the join and select the wrong live component in
each extractor. Require their entry postconditions to fail. Compare the
pinned constructors and projections in the same native C fixture on both
CPU targets, including raw word values on both sides of each class boundary.
