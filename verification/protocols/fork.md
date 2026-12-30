# Fork across library gates

The model checks outer-gate membership at copy and an empty set before
callback dispatch (C9), and that an unrepaired child still has all signals
masked and holds the abort gate (part of C5). It checks callback order and
snapshot membership. Gate pairing and LIFO release are built into the
transitions, not proved of the source. A peer can hold gettext while taking
the allocator; this is not a model of every nesting between units. The parent
and child branches have the same prefix and independent suffixes.

The finite search starts with two registrations, allows one peer operation
with at most one append, and one `fork` or `_Fork` (no recursive fork). It
models 13 outer gates (the ldso hook represents two locks), the internal abort
gate, three mask states, mask errors and syscall success/failure. The search
checks deadlocks and eventual completion with weak fairness of `Next`. It
assumes successful gate acquisition once a gate is free, callbacks that return,
successful mask restores, and successful child repair; it excludes callback
failure/termination, OOM during registration, signal delivery, weak memory,
more peers, and the behavior of other locks after bare `_Fork`. The model
does not establish that every source execution takes one of its steps.

| Model action | velc source | musl 1.2.6 |
|---|---|---|
| `Start`, `Prepare` | `crates/velc-process/src/standalone.rs:137–146`, `atfork.rs:62–100` | `src/process/fork.c:47–53`; `src/thread/pthread_atfork.c:20–37`, holds its registry lock across dispatch and copy |
| `PeerStep` | `crates/velc-cat/src/gettext.rs:159–208`, `:117–131`, `:295–303`; `crates/velc-process/src/atfork.rs:105–135` | `bindtextdomain` in `src/locale/dcngettext.c:46–91` allocates with the gettext lock held; `src/thread/pthread_atfork.c:40–54` allocates before taking the registry lock |
| `BlockApp`, `Close` | `crates/velc-process/src/standalone.rs:146–171` | `src/process/fork.c:51–62` gates only when threaded; also AIO, thread creation and list locks; its ordinary gate order differs |
| `BlockAll`, `Copy` | `crates/velc-process/src/standalone.rs:112–120`, `:172–173` | `src/process/_Fork.c:29–42` blocks all and takes abort lock; fork or clone |
| `Repair` | `crates/velc-process/src/standalone.rs:120–123`; `crates/velc-rt/src/lib.rs:542–576` | `src/process/_Fork.c:13–26`; `src/process/fork.c:66–74` additionally invalidates other records and clears VM words in ordinary fork |
| `OpenAbort`, `Open` | `crates/velc-process/src/standalone.rs:124–127`, `:175–190`; `crates/velc-ldso/src/run.rs:223–242` | `src/process/_Fork.c:25–26`, `:40–42`; `src/process/fork.c:75–86` reopens its table in forward order and clears rather than unlocks its child copies |
| `After`, terminal | `crates/velc-process/src/standalone.rs:129–140`, `:148–151`, `:190–192`; `atfork.rs:70–100` | `src/process/fork.c:86–89` restores mask before after-handlers and preserves error across them; `_Fork` dispatches no handlers |

Musl runs prepare in reverse order and parent/child in registration order, as
velc does. In the modeled case with a populated registry and a peer, musl
holds its registry lock across callback dispatch and copy, serializing peer
registrations. Its empty-list path skips that lock. Velc allows a prepare
callback to wait for a peer to register without adding that registration to
the current snapshot. The model represents the append between callback
records, not a callback that remains active across the append; the native
late replay adds that rendezvous. This is not internal schedule equivalence.

Controls: force the prepare traversal forward (`let backwards = false` in
`atfork::run`): `PrepareOrder` fails on the first callback. Move allocator
acquisition above the other outer gates: TLC finds fork waiting on gettext
while the peer owns gettext and waits on the allocator. Restore the signal
mask before `__velc_after_fork` in the child: `Boundary` fails before repair.
These are model controls, not shipped changes. Four cover queries check the parent and
child projections in [`Fork.traces.json`](Fork.traces.json). The native test
replays the common witness with a third registration before fork on both
libraries and the late witness with the third registration during the first
prepare callback on velc only. Pipes record the child trace independently of
the parent's. The control substitutes `_Fork` for `fork` and must complete
with both callback logs empty, which the common projection rejects. The
replay observes callback selection, order and registration timing, not the
internal gate operations.
