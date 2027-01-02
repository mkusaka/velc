# Pending: Check the no-op C++ finalizer entry

**2027-01-02 · Trial**

Pinned musl leaves `__cxa_finalize` inert; process exit drains callbacks separately. The existing verified empty body already checks no unwind or invariant opening. A vacuous return-value postcondition would not check the missing effect. Instead check the executing symbol in the archive and owned interpreter: its complete body must be the single native ABI return, with no relocations in its span. Under V13 this returns to the caller without reading the sole unrestricted `void *` argument, writing memory, or draining callbacks. There is no other pointer or alias precondition. Keep the existing verified termination verdict.

Plant a store of the same instruction width and require the no-effects assertion to refuse it. Refuse the wrong archive index and retargeted dynamic export separately. Run the same C fixture against velc and pinned musl; call with both a matching nonnull DSO handle and NULL, check the handle and errno, and require the queued callback to run at process exit. Do not change the runtime body or move the symbol into the hosted DSO.
