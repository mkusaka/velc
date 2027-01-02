# Share one caller loan across overlapping string reads

**Status:** Pending integration.

**Scope:** Review 126 points 3–5 on AArch64 and x86-64. No change to the native string algorithms or C ABI.

Use an offset into the original tracked cells for each read view. Two views at different starts can borrow the same owner without constructing a second `PointsTo` or moving cells. The scanner relates the chosen cells to the actual operand, including provenance; page-local mask premises are unchanged. Check byte and word callers that pass `s` and `s + 1` to the C entries, and reject replacing the second operand with `s + 2` while keeping the original suffix. `wmemcmp` already uses one permission map keyed by pointer, and the emitted `memcmp` proof already permits overlapping reads in one memory. Neither needs a new runtime or proof path.

For `strlcat`, make the exclusive loan optional. The read-only case lends the first `n` nonzero destination bytes and the terminated source, even when they share one owner. At zero the destination view is empty. If the scan finds a NUL before the bound, only an exclusive disjoint loan can reach `fit_prefix`. Borrow through the appended bytes and the new NUL, not the supplied capacity. `strlcpy` similarly borrows only the written prefix including its terminator; the existing `strncat` contract already asks for the bounded payload and NUL. Check the exact sum and unchanged loan in the read-only caller; the wrong bound exposes a NUL and must fail the exclusive-loan precondition. Test read-only, overlapping, and zero/null destinations and short buffers at a guard page with `SIZE_MAX` bounds against pinned musl. Keep O2/O3/O6/O7, I14/I16, U3, and the existing architecture-specific mask and store premises.

The first trial was refused: it had not shown pointer provenance and offset at both starts, the Arm `dirname` importer still used the old zero-offset scanner premise, and the caller had not established the suffix's terminator. Do not replace these checks with an assumption. The fixed proof computes the addresses from the owned cells and supplies the same zero-offset cells to the other importers. The mask gate also rejected a stale whole-file fingerprint. The only change in the pinned SSE2 file is the ghost loan premise; keep the same instruction model and wrong versions.

The common entry contracts for `strncpy` and `stpncpy` already cover AArch64. Record the full result and frame on both CPUs. AArch64 additionally uses the checked mask and two-window copy under V7/V8. This does not promote native padding termination.
