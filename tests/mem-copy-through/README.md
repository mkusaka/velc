# memccpy prefix, destination frame and returned pointer

The native fixture uses two distinct owned mappings with readable/writable
pages bounded on both sides by inaccessible pages. Each call is valid for
the entire requested length, including zero. Inputs cover lengths and
alignments around scalar and vector boundaries, a request filling the page,
absent/first/middle/final and repeated matches, and delimiter integers whose
low byte agrees after unsigned conversion. The oracle checks the entire
source and destination pages and the actual result pointer. The same C object
runs with both static libraries and one PIE under both libc owners. This does
not attempt arbitrary invalid C pointers or establish the C memory model.

The actual memccpy uses a single modeled source/destination image across the
first-match search and real shared mover. Its contract relates the transfer
to that first match and includes the unchanged modeled frame, initialization,
and provenance. The negative shortens that transfer by one byte in the real
helper and requires a verification failure before object emission. Caller
allocation/lifetime, raw memory effects, and machine instruction semantics
remain trusted at the existing boundary.
