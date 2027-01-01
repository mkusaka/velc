# 0182: Credit the proved spawn attribute results

**2027-01-01 · Adopted**

The checked `posix_spawnattr_init` writes the complete zero value of the
native record. Destroy is a constant success that does not access it. The
four getters store the respective flag, process group, or signal set. The
four setters preserve every other field; rejected flags leave the complete
attribute alone. No part of the child process launch is included.

I1 covers the initialized live attribute, the exclusive writable outputs,
and the separate signal-set inputs. A signal set's tail need not contain
initialized integers. U3 covers erasure of output rights, not the reference
inputs to the setters. The zero initializer does not need initialized
storage, and destroy does not use an object right at all.

Refuse wrong field/store operands, flags accepted in error, initialization
of the wrong value, and a failure result from destroy. Keep the independent
wrong-destination refusal. Compare native size/layout, values and framing on
the combined result-H tip. Arm already has complete bounded results for
these names; count the ten new x86-64 result rows separately.
