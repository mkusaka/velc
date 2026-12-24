# Original BusyBox directory diff and cmp

Run make bbdiff-application with the normal pinned offline refs populated.
The checker copies the verified tagged BusyBox 1.37.0 git archive, enables
only the two applets plus directory/long-option support, and does not modify
upstream source. It then rebuilds both original applet members with
-nostdinc and the native candidate SDK. The common upstream BusyBox support
archives are built against pinned musl headers (not a whole-package SDK
claim). The same application members are used for all four runtime arms.
The compiler recipe is parsed as argv, never passed to a shell. Both archive
closures are exact, and the same PIE is replayed byte-for-byte under both
owned interpreters with libc.so as its only needed library. The JSON report
records archive/object and ELF digests.

The 11 cases cover recursive directory identity/divergence, directory
reporting, missing file diagnostics, binary/text comparisons and unified
output. Inputs are generated in the isolated scratch directory. Neither
applet produces a shell process, and no network, external command, ambient
locale, or user data is required at runtime. This is not a GNU diffutils test
or a complete BusyBox verification.
