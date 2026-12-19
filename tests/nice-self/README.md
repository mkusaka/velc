# Linux self-only nice
Pinned musl v1.2.6 nice uses PRIO_PROCESS and ID 0, queries the old
priority only for increments in [-39,39], clamps to [-20,19], and
translates setpriority EACCES to EPERM. The arithmetic widens before
adding; it does not overflow on extreme signed increments and retains
the pinned getpriority sentinel behavior. The public return is the
clamped, requested value on success, with the same possible -1 data
value as musl. There is no scheduler-policy, PID-selection, privilege
or capability extension.

The live native arms exercise only nice(0) in their own disposable
process, and check observed priority before and after: no scheduling
priority changes are made. Results use one object under pinned/static
and the same owned PIE. Nonzero requests and failures run only in a
separate static injected fixture whose private syscall filter traps
both underlying scheduler calls, with exact checked self-only arguments
and 18,287 arithmetic/errno cases. No unrelated PIDs, elevated policy,
or system state changes. If the guard cannot install no injected arm
receives credit. Live query/no-change policy refusal is separately
reported, failing the default gate (REQUIRE_REAL=0 permits a labelled
skip only).

Verus checks the actual query threshold, complete signed clamp,
independence from real previous priority outside the query window,
and errno remapping. Three real code mutations fail verification before
object emission. Kernel scheduling effects and C syscall wrapper
observations are not formally modeled.
