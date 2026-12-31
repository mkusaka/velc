------------------------------ MODULE Condition ------------------------------
EXTENDS Integers, Sequences, FiniteSets

CONSTANTS Shared, Fault
VARIABLE s
W == 1..2

Init == s = [w |-> [i \in W |-> [pc |-> "new", node |-> "none", error |-> "ok",
                                 snap |-> 0, door |-> FALSE]],
             owner |-> 0, seq |-> 0, count |-> 0, queue |-> <<>>, chosen |-> <<>>,
             debt |-> 0, broadcast |-> "idle", destroy |-> "idle", log |-> <<>>,
             lastWake |-> FALSE]

Enter(i) == /\ s.broadcast = "idle" /\ s.w[i].pc = "new" /\ s.owner = 0
            /\ s' = [s EXCEPT !.owner = i, !.w[i].pc = "entry"]
PreCancel(i) == /\ s.w[i].pc = "entry"
                /\ s' = [s EXCEPT !.w[i].pc = "held", !.w[i].error = "cancel"]
Register(i) == /\ s.w[i].pc = "entry"
               /\ s' = [s EXCEPT !.w[i].pc = "release", !.w[i].node = "queued",
                          !.queue = IF Shared THEN @ ELSE Append(@, i),
                          !.w[i].snap = s.seq, !.count = IF Shared THEN @ + 1 ELSE @]
Release(i) == /\ s.w[i].pc = "release"
              /\ s' = [s EXCEPT !.owner = 0, !.w[i].pc = "wait"]
Changed(i) == IF Shared THEN s.w[i].snap # s.seq ELSE s.w[i].door
Park(i) == /\ s.w[i].pc \in {"wait", "waitChosen"} /\ ~Changed(i)
           /\ s' = [s EXCEPT !.w[i].pc = IF @ = "wait" THEN "parked" ELSE "parkedChosen"]
Error(i) == /\ s.w[i].pc \in {"wait", "parked"}
            /\ \E e \in {"timeout", "cancel"} :
                s' = [s EXCEPT !.w[i].pc = "resolve", !.w[i].error = e]
Recognize(i) == /\ s.w[i].pc \in {"wait", "waitChosen"} /\ Changed(i)
                /\ s' = IF Shared THEN [s EXCEPT !.w[i].pc = "resolve"]
                        ELSE [s EXCEPT !.w[i].pc = "relock", !.w[i].error = "ok",
                                       !.w[i].node = "none"]
Resolve(i) == /\ s.w[i].pc = "resolve"
              /\ CASE Shared ->
                    s' = [s EXCEPT !.w[i].pc = "relock", !.w[i].node = "none",
                           !.w[i].error = IF @ = "cancel" /\ Changed(i) THEN "ok" ELSE @,
                           !.count = @ - 1,
                           !.lastWake = @ \/ (s.count = 1 /\ s.destroy \in {"wake", "drain"})]
                   [] s.w[i].node = "taken" -> s' = [s EXCEPT !.w[i].pc = "waitChosen"]
                   [] s.w[i].node = "queued" ->
                     s' = [s EXCEPT !.w[i].pc = "withdraw", !.w[i].node = "leaving"]
Withdraw(i) == /\ ~Shared /\ s.w[i].pc = "withdraw" /\ s.broadcast # "scan"
               /\ s' = [s EXCEPT !.w[i].pc = "relock", !.w[i].node = "none",
                           !.queue = SelectSeq(@, LAMBDA j: j # i),
                           !.debt = IF s.w[i].node = "debt" THEN @ - 1 ELSE @]
Relock(i) == /\ s.w[i].pc = "relock" /\ s.owner = 0
             /\ s' = [s EXCEPT !.owner = i, !.w[i].pc = "held"]
Complete(i) == /\ s.w[i].pc = "held" /\ s.owner = i
               /\ s' = [s EXCEPT !.owner = 0, !.w[i].pc = "done",
                           !.log = Append(@, s.w[i].error)]

StartBroadcast == /\ s.broadcast = "idle" /\ s.owner = 0
                  /\ s' = [s EXCEPT !.owner = 3, !.broadcast = "scan"]
Pick == /\ ~Shared /\ s.broadcast = "scan" /\ Len(s.queue) # 0
        /\ LET i == Head(s.queue) IN
            s' = [s EXCEPT !.queue = Tail(@),
                  !.chosen = IF s.w[i].node = "queued" THEN Append(@, i) ELSE @,
                  !.debt = IF s.w[i].node = "leaving" THEN @ + 1 ELSE @,
                  !.w[i].node = IF @ = "queued" THEN "taken" ELSE "debt"]
DropGate == /\ ~Shared /\ s.broadcast = "scan" /\ Len(s.queue) = 0
            /\ s' = [s EXCEPT !.broadcast = "notify"]
SharedSeq == /\ Shared /\ s.broadcast = "scan"
             /\ s' = [s EXCEPT !.broadcast = "notify", !.seq = IF s.count # 0 THEN @ + 1 ELSE @]
WakeShared == [i \in W |-> IF s.w[i].pc = "parked"
                          THEN [s.w[i] EXCEPT !.pc = "wait"] ELSE s.w[i]]
Ring == /\ ~Shared /\ s.broadcast = "notify" /\ Len(s.chosen) # 0
        /\ (s.debt = 0 \/ Fault = "SkipPrivateHandshake")
        /\ LET i == Head(s.chosen) IN
            s' = [s EXCEPT !.chosen = Tail(@), !.w[i].door = TRUE,
                     !.w[i].pc = CASE @ = "parked" -> "wait"
                                   [] @ = "parkedChosen" -> "waitChosen"
                                   [] OTHER -> @]
BroadcastReturn == /\ s.broadcast = "notify" /\ Len(s.chosen) = 0
                   /\ (s.debt = 0 \/ Fault = "SkipPrivateHandshake")
                   /\ s' = [s EXCEPT !.broadcast = "done", !.log = Append(@, "broadcast"),
                              !.w = IF Shared THEN WakeShared ELSE @]
BeginDestroy == /\ s.broadcast = "done" /\ s.destroy = "idle"
                /\ s' = [s EXCEPT !.destroy = IF Shared /\ s.count # 0 THEN "wake" ELSE "drain",
                           !.seq = IF Shared /\ s.count # 0 THEN @ + 1 ELSE @]
DestroyWake == /\ s.destroy = "wake"
               /\ s' = [s EXCEPT !.destroy = "drain", !.w = WakeShared]
DestroyReturn == /\ s.destroy = "drain"
                 /\ (s.count = 0 \/ Fault = "SkipSharedDrain")
                 /\ s' = [s EXCEPT !.destroy = "gone", !.log = Append(@, "destroy")]
LastWake == /\ s.lastWake /\ s' = [s EXCEPT !.lastWake = FALSE]
BroadcasterUnlock == /\ s.owner = 3 /\ s.broadcast = "done"
                     /\ s' = [s EXCEPT !.owner = 0, !.log = Append(@, "release")]

Next == \/ \E i \in W : Enter(i) \/ PreCancel(i) \/ Register(i) \/ Release(i) \/ Park(i)
                         \/ Error(i) \/ Recognize(i) \/ Resolve(i) \/ Withdraw(i) \/ Relock(i) \/ Complete(i)
        \/ StartBroadcast \/ Pick \/ DropGate \/ SharedSeq \/ Ring \/ BroadcastReturn
        \/ BeginDestroy \/ DestroyWake \/ DestroyReturn \/ LastWake \/ BroadcasterUnlock
Spec == Init /\ [][Next]_s

Lifetime == s.destroy = "gone" =>
    /\ s.count = 0 /\ s.queue = <<>> /\ s.debt = 0
    /\ \A i \in W : s.w[i].node \notin {"queued", "leaving", "debt"}
MutexHandoff == \A i \in W : (s.w[i].pc \in {"entry", "release", "held"}) <=> s.owner = i
Count == Shared => s.count = Cardinality({i \in W : s.w[i].node = "queued"})

\* The native replay puts both returns after destruction without fixing their order.
Replay == s.log # <<"broadcast", "destroy", "release", "ok", "ok">>
=============================================================================
