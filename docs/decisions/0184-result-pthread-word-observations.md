# 0184: Credit pthread scalar attribute observations

**2027-01-01 · Adopted**

Each of the seven getters reads the pinned field of its native word and
returns zero after writing that exact value. These observations do not
consult kernel scheduling or mutex capability, which are relevant to
other calls. The live initialized input and separate writable result are
I1; only the tracked output right erases at the ABI (U3).

Flip the actual value written in every body and require its public
postcondition to fail. Compare the complete valid C calls with the pinned
native attribute fixtures. Count the seven new x86-64 results separately
from the existing Arm Kani results.
