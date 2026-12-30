------------------------------- MODULE Fork -------------------------------
EXTENDS Integers, Sequences

CONSTANT
    \* @type: Str;
    Fault
FaultNone == Fault = "None"
FaultForward == Fault = "PrepareForward"

\* One transition system per fork return branch. The parent and child share
\* the same prefixes up to Copy; after Copy neither uses the other's state.
VARIABLE
    (* @type: {pc: Str, held: Seq(Str), mask: Int, result: Str, repaired: Bool,
              worker: Int, registered: Int, snap: Int, duringPrepare: Bool,
              prepare: Seq(Int), after: Seq(Int)}; *)
    s

\* @type: Seq(Str);
Gates == <<"ldso", "registry", "keys", "exit", "gettext", "random", "namedsem",
           "stdio", "syslog", "timezone", "mntent", "locale", "allocator">>
N == Len(Gates)
CloseOrder == IF Fault = "AllocatorFirst"
              THEN <<Gates[N]>> \o SubSeq(Gates, 1, N - 1) ELSE Gates

Init == s = [pc |-> "start", held |-> <<>>, mask |-> 0, result |-> "none",
             repaired |-> FALSE, worker |-> 0, registered |-> 2, snap |-> 0,
             duringPrepare |-> FALSE, prepare |-> <<>>, after |-> <<>>]

\* The peer may allocate while it holds gettext, then optionally register one
\* handler. It cannot register while the registry gate is closed.
Held(g) == \E i \in 1..Len(s.held) : s.held[i] = g
PeerOwns(g) == s.worker \in 1..3 /\ (g = "gettext" \/ (s.worker = 2 /\ g = "allocator"))
PeerStep ==
    \/ /\ s.worker = 0 /\ s.result # "child" /\ ~Held("gettext")
       /\ s' = [s EXCEPT !.worker = 1]
    \/ /\ s.worker = 1 /\ ~Held("allocator") /\ s' = [s EXCEPT !.worker = 2]
    \/ /\ s.worker = 2 /\ s' = [s EXCEPT !.worker = 3]
    \/ /\ s.worker = 3 /\ s' = [s EXCEPT !.worker = 4]
    \/ /\ s.worker = 4 /\ ~Held("registry")
       /\ s' = [s EXCEPT !.worker = 5, !.registered = 3,
                          !.duringPrepare = (s.pc = "prepare" /\ Len(s.prepare) = 1)]

Start == /\ s.pc = "start"
         /\ \/ s' = [s EXCEPT !.pc = "prepare", !.snap = s.registered]
            \/ s' = [s EXCEPT !.pc = "blockAll"]

Prepare == /\ s.pc = "prepare"
           /\ IF Len(s.prepare) < s.snap
              THEN LET i == Len(s.prepare) + 1 IN
                   s' = [s EXCEPT !.prepare = Append(@,
                                      IF Fault = "PrepareForward" THEN i ELSE s.snap + 1 - i)]
              ELSE s' = [s EXCEPT !.pc = "blockApp"]
BlockApp == /\ s.pc = "blockApp"
            /\ \/ s' = [s EXCEPT !.pc = "close", !.mask = 1]
               \/ s' = [s EXCEPT !.pc = "after", !.result = "maskError"]
Close == /\ s.pc = "close"
         /\ IF Len(s.held) < N
            THEN LET g == CloseOrder[Len(s.held) + 1] IN
                 /\ ~PeerOwns(g)
                 /\ s' = [s EXCEPT !.held = Append(@, g)]
            ELSE s' = [s EXCEPT !.pc = "blockAll"]
BlockAll == /\ s.pc = "blockAll"
            /\ \/ s' = [s EXCEPT !.pc = "copy", !.mask = 2, !.held = Append(@, "abort")]
               \/ s' = [s EXCEPT !.pc = IF s.snap = 0 THEN "done" ELSE "open",
                                  !.result = "maskError"]
Copy == /\ s.pc = "copy"
        /\ \E r \in {"parent", "child", "forkError"} :
            s' = [s EXCEPT !.pc = IF r = "child" THEN "repair" ELSE "openAbort",
                          !.result = r, !.worker = IF r = "child" THEN 5 ELSE @,
                          !.mask = IF r = "child" /\ Fault = "UnmaskEarly" THEN 0 ELSE @]
Repair == /\ s.pc = "repair"
          /\ s' = [s EXCEPT !.pc = "openAbort", !.repaired = TRUE]
OpenAbort == /\ s.pc = "openAbort"
             /\ s' = [s EXCEPT !.pc = IF s.snap = 0 THEN "done" ELSE "open",
                                !.mask = IF s.snap = 0 THEN 0 ELSE 1,
                                !.held = SubSeq(@, 1, Len(@) - 1)]
Open == /\ s.pc = "open"
        /\ IF Len(s.held) > 0
           THEN s' = [s EXCEPT !.held = SubSeq(@, 1, Len(@) - 1)]
           ELSE s' = [s EXCEPT !.pc = "after", !.mask = 0]
After == /\ s.pc = "after"
         /\ IF Len(s.after) < s.snap
            THEN s' = [s EXCEPT !.after = Append(@, Len(@) + 1)]
            ELSE s' = [s EXCEPT !.pc = "done"]

Next == PeerStep \/ Start \/ Prepare \/ BlockApp \/ Close \/ BlockAll \/ Copy
        \/ Repair \/ OpenAbort \/ Open \/ After \/ (s.pc = "done" /\ UNCHANGED s)
Spec == Init /\ [][Next]_s /\ WF_s(Next)

PrepareOrder == \A i \in 1..Len(s.prepare) : s.prepare[i] = s.snap + 1 - i
Boundary == /\ s.pc = "copy" =>
                  /\ s.mask = 2 /\ Held("abort")
                  /\ s.snap # 0 => \A i \in 1..N : Held(Gates[i])
            /\ (s.result = "child" /\ ~s.repaired) => (s.mask = 2 /\ Held("abort"))
            /\ s.pc \in {"after", "done"} =>
                  /\ s.held = <<>> /\ s.mask = 0 /\ Len(s.prepare) = s.snap
                  /\ \A i \in 1..Len(s.after) : s.after[i] = i
                  /\ s.result = "child" => s.repaired /\ s.worker = 5
            /\ s.pc = "done" => Len(s.after) = s.snap
Progress == <>(s.pc = "done")

\* Deliberately false cover properties. Dump the terminal projections for
\* one live peer; late registration is only replayed on velc.
Common(r) == ~(s.pc = "done" /\ s.result = r /\ s.snap = 3)
Late(r) == ~(s.pc = "done" /\ s.result = r /\ s.snap = 2 /\ s.duringPrepare)
CommonParent == Common("parent")
CommonChild == Common("child")
LateParent == Late("parent")
LateChild == Late("child")
=============================================================================
