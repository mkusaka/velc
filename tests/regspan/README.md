This source-only followup strengthens successful native regex capture
publication. The actual capture open/close and substring windows require
ordered byte offsets, with no wrap or unsigned reinterpretation of
the absent sentinel. Before any caller-buffer write, the requested
captured slots are validated numerically and (for UTF-8) at byte
boundaries that cannot point into a continuation sequence. The proof
tracks the output image of all requested slots including surplus
entries padded with (-1,-1); zero requested slots perform no writes.
Failure and REG_NOSUB isolation are independently guard-tested. Callers
remain responsible for the CPU/kernel-backed, aligned writable extent.
The model trusts the actual external C store adapter; it does not prove
the entire matching and ranking engine or unvalidated backreferences.

Native glob is unchanged and still uses the shared locale-aware fnmatch
path. The same runtime build additionally runs an independent audit over
invented private directory names for C and C.UTF-8, ordinary ranges,
classes, separators, escaped units and flags. It does not search real
home directories or config files and makes no collation claim.

Both gates link each original C object unchanged with pinned musl and
native static and owned PIE. The emitted observation streams are
compared before removal. Existing standalone regex compatibility gates
remain authoritative separately and were rerun.
