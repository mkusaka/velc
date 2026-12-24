# Read-only affinity projection

Run `bash tests/pthread-affinity-query/check.sh target/velc` and
`bash tests/pthread-affinity-query/negative.sh target/velc` after a normal build.

Eight sizes times four owned/live thread relationships yield 32 rows per arm.
Both read APIs in each row are compared with a read-only Linux call into a
distinct, equally sized buffer. Success must preserve errno, match the real
mask prefix, zero just the requested tail, and not touch neighboring bytes.
Errors must preserve the pthread errno or publish errno through the sched
interface, respectively. The same C object checks fixed musl, velc static,
velc static PIE, and both providers of one dynamic executable. Only self and
the fixture's own live main and worker are queried. No writable-affinity
call is used. The printed rows do not reveal any CPU IDs.

Verified production helpers select the exact fill range for a successful
kernel-reported size, decline an out-of-contract size without a fill plan,
and calculate the negative errno word for the existing publication path.
The theorem does not cover object/TCB lifetime, atomic synchronization,
what the kernel writes, or kernel behavior. The two intentional wrong-word
edits must fail at the respective postconditions without generating objects.
