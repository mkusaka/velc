# 0234: Model native delegate success without clobbering errno

**2027-01-02 · Adopted**

The step-127 `nice` check wrote errno at both delegate stubs even on
success. That hid a wrapper that cleared errno before `setpriority`.
Musl leaves errno alone on a successful call (including priority -1 as a
successful value). Record the errno entering each delegate. Check what
survives query success or failure, a skipped query, and successful or
failed set; only EACCES on a failed set is remapped. Refuse both a clear
before `setpriority` and a clear on the success return.

Audit the three native bounded hand-ins for the same defect. Model
`getenv` without an errno write. Successful `ttyname_r`, eventfd I/O,
wait4, clock setter/query, timestamp, close, and lseek delegates preserve
incoming errno. Check the observed errno before each delegate when it is
modeled at the C boundary. `ttyname_r` can fail before writing or after
publishing a prefix. Eventfd models the actual returned byte count and
leaves the remainder untouched, including uninitialized caller storage.
`timespec_get` leaves output unchanged when its clock request fails.

Raw clock, winsize, terminal PID, legacy getrlimit and zero-length readlink
models no longer manufacture a successful output on failure. A timed
wait may leave its scratch timeout unchanged. Raw syscalls do not write
libc errno. Unchanged kernel-only passthroughs, pure metadata, no-op
entries and sigset operations did not overwrite it in their models.

The first x86-64 trial (53240607504) passed all 44 mutation controls but
failed the ttyname byte-frame check: the requested capacity shadowed the
actual byte count in the harness. Keep both values distinct; the frame
assertion still uses the byte count, not the capacity.

The repaired checks still execute the shipped entry. No product code,
new trust, reviewed pins, or atomic operations change. Signals, kernel
writes not modeled here, runtime speed and size are not new proof claims.
