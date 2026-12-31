# 0088: Caller-stack placement for TLS and thread-specific data

**2026-12-31 · Proposed**

State: proposed. No caller-stack reuse is enabled.

## Goal and evidence

Avoid mapping and unmapping a separate thread record when a caller provides a stack and musl 1.2.6 would use that stack for its own record. Do not change owned stacks or offer a new public knob.

[On AArch64](https://github.com/mkusaka/velc/actions/runs/52863741086) and [x86-64](https://github.com/mkusaka/velc/actions/runs/52863746412), a 256 KiB caller stack with no program TLS gave velc one `mmap` and one `munmap` per create/join; musl made neither. Both made one `clone`. With a 64 KiB TLS image, both mapped and unmapped once. The default-stack control mapped, protected, and unmapped once in both libraries. These are syscall counts, not a timing estimate.

## Admission and layout

In musl's `src/thread/pthread_create.c`, `need = libc.tls_size + __pthread_tsd_size`. The caller-stack branch requires **both** `need < supplied_size / 8` and `need < 2048`. It aligns the high end down to 16 bytes, reserves and zeros the record/TLS/TSD at that end, then starts the child below the reservation. Otherwise it maps the record separately. Neither comparison permits equality.

The first experiment admits only a conservative static, no-`PT_TLS` subset of that predicate; default/owned stacks, dynamic images, and uncertain layouts fall back. In the corresponding musl LP64 static layout, the 200-byte `struct pthread`, two DTV words, minimum alignment and AArch64 gap/rounding fit below 256 bytes without an executable TLS image. At most 128 pointer-sized TSD slots add 1,024 bytes; a 1,280-byte bound therefore also covers a link with the key implementation. The experiment uses that reference bound separately from its proof of the actual Velc reservation. Prove the original bounds do not wrap, the reduced launch top has the target alignment, the reservation is in writable caller storage and disjoint from the remaining stack, and the latter keeps its minimum size. Reject any case for which the proof cannot establish these facts before writing caller storage.

Velc's current `TCB_BYTES` is 2,640 before alignment or TLS. The record reserves a 2,048-byte key area starting at offset 320, with the DTV starting at 2,368; AArch64 also derives the record from `TP - 2640`. That layout cannot fit a 2,048-byte budget. A larger Velc reservation requires a distinct bound for its actual footprint, even if the corresponding musl link qualifies. It would also reduce the usable stack reported by `pthread_getattr_np` by a different amount from musl. Do not hide that difference by reporting bytes that the record occupies. If matching the same actual reservation limits is required, the current layout admits no borrowers; compacting the record is a separate ABI and proof change.

## Lifetime and ownership

A stack supplied by the caller is writable for the new thread and must not be reused while it or the kernel can still access it. Musl relies on such a stack loan when it initializes and uses an embedded record; for a thread that was created successfully, however, musl's clear-TID address is the process thread-list lock and not a word in the record. This is not every kernel access: when explicit scheduling fails, the child points clear-TID at `args->control` on that stack and the creator waits for it, and a robust list head that stays registered through exit lies in the record and is read by the kernel before clear-TID. Velc's clone gives the kernel `Thread.alive` at offset 232, inside the record. A borrowed implementation must keep that word live through kernel clear-TID, not merely until `Thread.tid` is zero or `phase == EXITED`. A return from a start routine or a notification from a cleanup callback is not clearance.

On join, keep the existing kernel wait and exclusive reaper handoff before returning the stack to its caller. A successful `pthread_detach` can occur after creation, so initially joinable attributes are not a substitute for handling detached exit. Detached borrowed storage must never reach the private self-unmap path; a refused clear-TID disarm must not make an early stack reuse safe. On clone refusal the child never ran; on scheduling refusal the child must first leave the gate and clear the TID. Neither path may unmap a caller region or drop a live record. Do not add a caller promise that musl does not already require.

## Proof and test boundary

Keep `velc-thread_unit::state::plan` and `owned_stack_base` for the current paths. A separate borrowed placement proof must relate the original low/high bounds, the aligned reservation, and the launch SP; it would feed the existing x86-64 `startup_checks::new_record` and AArch64 `tls_above::place` contracts. Split `velc-rt::populate_at` initialization from disposal: zero valid borrowed storage explicitly and do not let its existing error branches unmap it. Carry owned/borrowed disposal into `reclaim_range`, `release`, and detached exit without weakening the `unique_reaper` and clear-TID obligations.

An address-range proof alone does not lend memory or show that the loan survives the kernel; identify how the existing caller-stack and kernel obligations supply both. If proving initialization or post-exit use requires assuming a stronger caller loan, a new disarm guarantee, or unverifiable layout ownership, stop without enabling the borrowed path. Check strict thresholds, alignment and near-minimum stack bounds with rejected wrong versions. For a viable implementation, trace eligible and fallback cases again, cover join, late detach, cancellation, and refused clone/scheduling, and rerun paired lifecycle timing and linked-size measurements.

## Experiment result

The static no-`PT_TLS` prototype removed both mapping syscalls and brought the caller-stack case to 0.983× musl on [AArch64](https://github.com/mkusaka/velc/actions/runs/52872269552) and 0.805× on [x86-64](https://github.com/mkusaka/velc/actions/runs/52872264927). Those runs passed join, cancellation, detach after creation, reuse after task disappearance, and rollback after refused clone or scheduling. They also grew the lifecycle link by 440 and 558 bytes respectively. Removing the borrow entry from the [AArch64](https://github.com/mkusaka/velc/actions/runs/52873166783) and [x86-64](https://github.com/mkusaka/velc/actions/runs/52873161814) C11-only links still left the pthread lifecycle links 448 and 557 bytes larger. The tests do not establish that reuse is safe for every caller.

The prototype proved reservation geometry and zeroing, not the lifetime of a writable borrow obtained from an attribute. The attribute stores an address and size, not a live permission that can be handed to the kernel. In particular, the detach handoff can succeed before the target exits and returns no clearance to the caller. Keeping an in-stack clear-TID word would need either a justification that the existing stack contract covers that additional kernel access after the last user-space stack access, or a protocol that moves the kernel's accesses out of borrowed storage. Musl moves the clear-TID word of a successfully created thread, which alone does not cover the robust list or the failed-scheduling path. Neither was established here. Do not enable the prototype or treat its local proofs as a new public safety result.
