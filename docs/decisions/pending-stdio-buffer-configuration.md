# Pending: Verify FILE buffer configuration

**2027-01-02 · Trial**

`setvbuf` and `setbuf` declare both pointer parameters `restrict`; `setbuffer` has an unrestricted FILE and buffer pointer, and `setlinebuf` has just one unrestricted FILE pointer. The model asks for no backing storage when none is installed. Replacing storage can reuse bytes of the active backing object, including a shifted view, provided their provenance agrees. It does not model a replacement overlapping the FILE metadata that it modifies. Do not credit those replacement entries for that case or claim any new lifetime or I/O result.

Use the actual fields of the live serialized FILE (I38), not a modeled callback. The invalid-mode path still clears line buffering and leaves the remaining state and errno alone. A valid mode sets the configured flag and changes only the appropriate buffer metadata. `setlinebuf` installs nothing and leaves the Buffer unchanged. Keep Kani's native adapter input domains, frames, errno assertions and their controls. Exercise the reserve boundary and no-backing path through the common guard-page suite. Require both target proofs, intended wrong-version failures, native parity, and unchanged objects before promotion. The first x86-64 trial stopped at the Rust import-order check, before verification.
