# BusyBox 115: native runtime selection gate

This extends the locked static link check, not the applet configuration.
Each replay links one verified set of original app objects against pinned
musl and the candidate crt/libvelc.a and checks the existing no-runtime
negative link. Both runnable ELFs must be truly static and unresolved-free.
The runtime step rechecks ELF hashes. A failed candidate link does not run
the fixture harness and cannot yield a passing runtime report.

The 129 rows exercise 110 of 115 configured applets, recording selected
names, excluded names and the reasons for exclusions. Nontrivial variable-driven examples
invoke awk sin, cos, exp, log, atan2 and exponentiation/pow. The exact awk
object must import all six names; the approved native archive member, final
defined ELF symbols, and map presence are checked for each. These particular
arithmetic rows are semantic spot checks, not libm ULP tests.

Every row has externally fixed expected reference semantics. Status and
stdout/stderr are recorded and compared; declared filesystem effects and
unchanged fixture files are checked recursively by type, permissions and
contents. Tests write only to independent temporary fixtures; output files
and core dumps are bounded and timed-out process groups killed. Explicit
UTC date and timestamp fixtures avoid current time dependencies. Relative
paths and actual private helper links prevent invoking host commands.
The terse stat rows check only path, size, mode, link count, and mtime;
they ignore numeric ownership, inode/device, ctime/atime and allocator
bookkeeping. This is a declared projection, unlike the byte-exact stdout
tests. No verbose account-name stat or account database lookup is selected.
The suite creates and changes only disposable fixtures. It checks actual
private copy/rename/link/unlink/chmod, segmentation, FIFO type (never
opened), delete/creation, codecs, and lock acquisition/contended denial.
Codec outputs are independently decoded back to the fixture and then
compared byte-for-byte. The ASCII chart oracle validates all 128 values,
and cryptographic hashes use independent Python references. The du
oracle uses only the disposable input's allocated block count. No
relative-path test or lock test spawns a host command: child applets
reenter the selected static ELF through that fixture's private link.

The five additional holdouts exercise the original configured applets:
synthetic LOGNAME only (both libc implementations use getenv for getlogin_r);
uname -s with expected Linux, never printing hostname, kernel release, version,
or machine; nice -n 0 applies no priority adjustment and reexecs the same
arm's fixture child; time prints a fixed literal and the same child status,
not wall time, CPU time, or resource usage; yes prints exactly the sampled
seven lines to a private pipe, then the harness closes that pipe and requires
SIGPIPE. The reader caps retained bytes, deadlines and process lifetime.
The five remaining exclusions are account database access (id, including
id -u, and whoami), CPU topology probing (nproc), a detached timeout
supervisor that would escape this fixture's process group (timeout), and
terminal-controlled repetition (watch). No network, live device, process list,
terminal, privileged command, or host-file fixture is used. Zero-duration sleep
calls deliberately assert exit semantics only, with no timing check.
The same distinction applies to singleton shuffling, the clock-free
literal ts prefix, nohup's child pass-through and tty's private-pipe
negative result; the JSON records those restricted semantics explicitly.
This is not per-option or arbitrary-input applet compatibility and is
not a sandbox for an untrusted candidate executable.

Validation-only mode `--reference-fixtures-only` checks fixture semantics
without a runnable candidate, and labels the JSON accordingly. Do not
present it as native parity. Ordinary runs require both arms and write
`link-report.json` and `runtime-report.json` into a fresh output directory.
Use `--checkout` to rebuild the tagged archive, or `--built-tree` with the
existing exact pinned-object manifest. The Make target uses `--checkout`.

Stage: `python3 stage.py REPO FRESH_OUT` then review and apply the patch.
It does not edit the source repo or approve verification review hashes.
`make busybox-wide-runtime` replays the current selected suite.
