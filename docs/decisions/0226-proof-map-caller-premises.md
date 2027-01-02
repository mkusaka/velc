# 0226: Refuse proof-map rows that omit erased C-entry premises

**2027-01-02 · Adopted**

The premise document names the scope of each assumption. It can lose an
entry without invalidating Verus's proof of the body: batch P's four
append/copy names did so before `bf96c7a9`. A proven implementation now
uses the scanned export and parameter types to require its own U3 for
`Tracked` or `Ghost` inputs. A native reference, or a raw pointer named in
the entry's `requires`, also requires a caller-object premise in group I
on that entry and target. A scalar call with only an erased history
(e.g. `fpathconf`) needs U3 but not an invented object loan. This is an
audit of the source boundary, not inference of the semantics of arbitrary
predicates or automatic assignment of a premise. A callee's premise or
another linked provider's premise cannot satisfy the entry's check.

The wrong-input tests remove U3 or I14 from `strcat` on both targets,
while leaving the proof, body, and other premise intact. The checker
must refuse specifically the missing premise in each case. Arm's
ordinary `frexp`/`frexpf` entries keep their existing target distinction;
the x86-64 entries and `fesetenv` already name I33/I34 and U3 on this
base. The four batch-P names already name I14/U3 on this base as well.

The map diff changes only the assumptions column for these 20 names
(40 rows, both targets):

- Add I1 and U3: `__year_to_secs`, `ctermid`, `hasmntopt`, `insque`,
  `remque`, `pthread_barrierattr_init`, `pthread_condattr_init`,
  `pthread_mutexattr_init`, `pthread_rwlockattr_getpshared`,
  `pthread_rwlockattr_init`.
- Add I22 and U3: `posix_spawn_file_actions_init`.
- Add U3: `pthread_attr_init` already reported I1 through its callees;
  both I1 and U3 now name the entry itself.
- Add I1: `malloc_usable_size`, `mtx_destroy`, `mtx_init`,
  `pthread_barrier_init`, `pthread_getcpuclockid`, `pthread_mutex_init`,
  `pthread_spin_init`, `pthread_spin_unlock`. Existing allocation and
  concurrent-object conditions still apply; the shape premise does not
  strengthen the access or lifetime contract.

No runtime sources, proof contracts, ABI files, or verdicts change.
