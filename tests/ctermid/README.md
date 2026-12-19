# Pinned ctermid
ctermid returns "/dev/tty" and never depends on an actual controlling
terminal. It does not open a path, discover a tty, query process identity,
or change errno. The historical char* returned for NULL denotes immutable
static storage. The caller-provided branch writes exactly nine bytes
including NUL, without reading caller storage; POSIX L_ctermid is 20.

check.sh compares one input object in musl/static velc/owned PIE,
includes a nine-byte output ending at a private inaccessible page,
and checks exact C/C++ POSIX declaration and strong ELF metadata.
The proof checks the actual nine-byte array used for the raw write.
The nullable C dispatch, static allocation and memory write are
reviewed trust boundaries. The negative test changes the production
NUL and requires a failed postcondition before an object can be emitted.
