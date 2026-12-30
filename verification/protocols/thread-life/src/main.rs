use stateright::{Checker, Model, Property};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Creator {
    Ready,
    Plan,
    Reserved,
    Cloned,
    Published,
    Released,
    Returned,
    Reject,
    Abandon,
}
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Worker {
    Absent,
    Gate,
    Entry,
    Check,
    Body,
    Cleanup,
    Keys,
    Block,
    Unlink,
    Tid,
    Robust,
    Stdio,
    Diagnostic,
    Tls,
    Commit,
    PublishExit,
    Disarm,
    Unmap,
    SysExit,
    Gone,
}
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Phase {
    Joinable,
    Detached,
    Exiting,
    Exited,
}
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Waiter {
    Idle,
    Check,
    Claim,
    Detach,
    Mask,
    Wait,
    Restore,
    Read,
    Release,
    Cancel,
    Done,
}
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Mode {
    Enabled,
    Disabled,
    Async,
}
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Outcome {
    None,
    Return,
    Canceled,
}
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Process {
    Running,
    MainExit,
    WorkerExit,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
struct State {
    creator: Creator,
    worker: Worker,
    phase: Phase,
    waiter: Waiter,
    generation: u8,
    mapped: bool,
    listed: bool,
    tid: bool,
    counted: bool,
    main: bool,
    process: Process,
    key_registered: bool,
    alive: bool,
    old_exit: bool,
    gate_wait: bool,
    gate_asleep: bool,
    wake_due: bool,
    diagnostic: bool,
    tls: bool,
    drops: u8,
    mode: Mode,
    pending: bool,
    outcome: Outcome,
    timed_out: bool,
    join_pending: bool,
    claim: bool,
    canceled_claim: bool,
    detaching: bool,
    joined: u8,
    canceled_joined: u8,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Action {
    Allocate(bool),
    Reserve,
    PlanError,
    Clone,
    CloneError,
    SchedError,
    Publish,
    ParkGate,
    SleepGate,
    ReleaseGate,
    WakeGate,
    ReturnCreate,
    Abandon,
    ChooseMode(Mode),
    SetDiagnostic,
    RequestWorker,
    Checkpoint,
    FinishBody,
    DeliverAsync,
    WorkerStep,
    DisarmError,
    KernelExit,
    OldExit,
    Join,
    Detach,
    Claim,
    WaitStep,
    Timeout,
    RequestJoiner,
    CancelJoin,
    ExitMain,
}

struct Life {
    early_reap: bool,
}

impl Model for Life {
    type State = State;
    type Action = Action;

    fn init_states(&self) -> Vec<State> {
        vec![State {
            creator: Creator::Ready,
            worker: Worker::Absent,
            phase: Phase::Joinable,
            waiter: Waiter::Idle,
            generation: 0,
            mapped: false,
            listed: false,
            tid: false,
            counted: false,
            main: true,
            process: Process::Running,
            key_registered: false,
            alive: false,
            old_exit: false,
            gate_wait: false,
            gate_asleep: false,
            wake_due: false,
            diagnostic: false,
            tls: false,
            drops: 0,
            mode: Mode::Enabled,
            pending: false,
            outcome: Outcome::None,
            timed_out: false,
            join_pending: false,
            claim: false,
            canceled_claim: false,
            detaching: false,
            joined: 0,
            canceled_joined: 0,
        }]
    }

    fn actions(&self, _: &State, out: &mut Vec<Action>) {
        use Action::*;
        out.extend([
            Allocate(false),
            Allocate(true),
            Reserve,
            PlanError,
            Clone,
            CloneError,
            SchedError,
            Publish,
            ParkGate,
            SleepGate,
            ReleaseGate,
            WakeGate,
            ReturnCreate,
            Abandon,
            ChooseMode(Mode::Enabled),
            ChooseMode(Mode::Disabled),
            ChooseMode(Mode::Async),
            SetDiagnostic,
            RequestWorker,
            Checkpoint,
            FinishBody,
            DeliverAsync,
            WorkerStep,
            DisarmError,
            KernelExit,
            OldExit,
            Join,
            Detach,
            Claim,
            WaitStep,
            Timeout,
            RequestJoiner,
            CancelJoin,
            ExitMain,
        ]);
    }

    fn next_state(&self, prev: &State, act: Action) -> Option<State> {
        use Action::*;
        use Creator as C;
        use Waiter as J;
        use Worker as W;
        let mut s = prev.clone();
        if s.process != Process::Running {
            return None;
        }
        match act {
            Allocate(detached)
                if s.main
                    && !s.mapped
                    && s.generation < 2
                    && matches!(s.creator, C::Ready | C::Returned)
                    && matches!(s.waiter, J::Idle | J::Done) =>
            {
                if s.worker == W::SysExit {
                    // No action of this retired generation uses its user stack or record.
                    s.old_exit = true;
                }
                s.generation += 1;
                s.mapped = true;
                s.tls = true;
                s.alive = true;
                s.creator = C::Plan;
                s.phase = if detached {
                    Phase::Detached
                } else {
                    Phase::Joinable
                };
                s.worker = W::Absent;
                s.waiter = J::Idle;
                s.outcome = Outcome::None;
                s.mode = Mode::Enabled;
                s.pending = false;
                s.gate_wait = false;
                s.gate_asleep = false;
                s.timed_out = false;
                s.claim = false;
                s.detaching = false;
            }
            Reserve if s.creator == C::Plan => {
                s.counted = true;
                s.creator = C::Reserved;
            }
            PlanError if s.creator == C::Plan => s.creator = C::Abandon,
            Clone if s.creator == C::Reserved => {
                s.key_registered = true;
                s.tid = true;
                s.worker = W::Gate;
                s.creator = C::Cloned;
            }
            CloneError if s.creator == C::Reserved => s.creator = C::Abandon,
            SchedError if s.creator == C::Cloned => s.creator = C::Reject,
            Publish if s.creator == C::Cloned => {
                s.listed = true;
                s.creator = C::Published;
            }
            ParkGate
                if s.worker == W::Gate
                    && !s.gate_wait
                    && matches!(s.creator, C::Cloned | C::Published) =>
            {
                s.gate_wait = true
            }
            SleepGate
                if s.worker == W::Gate
                    && s.gate_wait
                    && !s.gate_asleep
                    && matches!(s.creator, C::Cloned | C::Published) =>
            {
                s.gate_asleep = true
            }
            ReleaseGate if s.worker == W::Gate && matches!(s.creator, C::Published | C::Reject) => {
                s.wake_due = s.gate_wait;
                s.worker = if s.creator == C::Reject {
                    W::SysExit
                } else {
                    W::Entry
                };
                if s.creator == C::Published {
                    s.creator = C::Released;
                }
            }
            WakeGate if s.wake_due => {
                s.wake_due = false;
                s.gate_asleep = false;
            }
            ReturnCreate if s.creator == C::Released && !s.wake_due => s.creator = C::Returned,
            Abandon
                if s.creator == C::Abandon
                    || (s.creator == C::Reject && s.worker == W::Gone && !s.wake_due) =>
            {
                s.counted = false;
                s.tid = false;
                s.tls = false;
                s.mapped = false;
                s.creator = C::Returned;
            }
            ChooseMode(mode) if s.worker == W::Entry && !s.gate_asleep => {
                s.mode = mode;
                s.worker = W::Check;
                // pthread_setcanceltype acts on a request that is already there.
                if mode == Mode::Async && s.pending {
                    s.outcome = Outcome::Canceled;
                    s.worker = W::Cleanup;
                }
            }
            SetDiagnostic if s.worker == W::Check && !s.diagnostic => s.diagnostic = true,
            RequestWorker
                if s.main
                    && matches!(s.waiter, J::Idle | J::Done | J::Cancel)
                    && s.creator == C::Returned
                    && s.mapped
                    && !s.detaching
                    && !s.pending
                    && s.phase != Phase::Detached =>
            {
                s.pending = true
            }
            Checkpoint if s.worker == W::Check => {
                if s.pending && s.mode != Mode::Disabled {
                    s.outcome = Outcome::Canceled;
                    s.worker = W::Cleanup;
                } else {
                    s.worker = W::Body;
                }
            }
            DeliverAsync
                if matches!(s.worker, W::Check | W::Body) && s.pending && s.mode == Mode::Async =>
            {
                s.outcome = Outcome::Canceled;
                s.worker = W::Cleanup;
            }
            FinishBody if s.worker == W::Body => {
                s.outcome = Outcome::Return;
                s.worker = W::Cleanup;
            }
            WorkerStep => {
                s.worker = match s.worker {
                    W::Cleanup => W::Keys,
                    W::Keys => W::Block,
                    W::Block if s.main => {
                        s.counted = false;
                        W::Unlink
                    }
                    W::Block => {
                        s.process = Process::WorkerExit;
                        W::Block
                    }
                    W::Unlink => {
                        s.listed = false;
                        W::Tid
                    }
                    W::Tid => {
                        s.tid = false;
                        W::Robust
                    }
                    W::Robust => W::Stdio,
                    W::Stdio => W::Diagnostic,
                    W::Diagnostic => {
                        if s.diagnostic {
                            s.drops += 1;
                            s.diagnostic = false;
                        }
                        W::Tls
                    }
                    W::Tls => {
                        s.tls = false;
                        W::Commit
                    }
                    W::Commit if s.phase == Phase::Joinable => {
                        s.phase = Phase::Exiting;
                        W::PublishExit
                    }
                    W::Commit => W::Disarm,
                    W::PublishExit => {
                        s.phase = Phase::Exited;
                        W::SysExit
                    }
                    W::Disarm => {
                        s.key_registered = false;
                        W::Unmap
                    }
                    W::Unmap => {
                        s.mapped = false;
                        W::SysExit
                    }
                    _ => return None,
                }
            }
            DisarmError if s.worker == W::Disarm => s.worker = W::SysExit,
            KernelExit if s.worker == W::SysExit && !s.gate_asleep => {
                if s.key_registered {
                    s.alive = false;
                    s.key_registered = false;
                }
                s.worker = W::Gone;
            }
            OldExit if s.old_exit => s.old_exit = false,
            Join if s.main
                && s.creator == C::Returned
                && s.waiter == J::Idle
                && s.mapped
                && s.phase != Phase::Detached =>
            {
                s.waiter = J::Check
            }
            Detach
                if s.main
                    && s.creator == C::Returned
                    && s.waiter == J::Idle
                    && s.mapped
                    && s.phase != Phase::Detached =>
            {
                s.detaching = true;
                s.waiter = J::Claim;
            }
            Claim if s.waiter == J::Claim => {
                s.claim = true;
                s.waiter = if s.detaching { J::Detach } else { J::Mask };
            }
            WaitStep => {
                s.waiter = match s.waiter {
                    J::Check if s.join_pending => J::Cancel,
                    J::Check => J::Claim,
                    J::Detach if s.phase == Phase::Joinable => {
                        s.phase = Phase::Detached;
                        J::Done
                    }
                    J::Detach => J::Wait,
                    J::Mask => J::Wait,
                    J::Wait if !s.alive || (self.early_reap && s.phase == Phase::Exited) => {
                        J::Restore
                    }
                    J::Restore => J::Read,
                    J::Read if s.detaching => J::Release,
                    J::Read if s.phase == Phase::Exited && s.outcome != Outcome::None => {
                        s.joined += 1;
                        if s.outcome == Outcome::Canceled {
                            s.canceled_joined += 1;
                        }
                        J::Release
                    }
                    J::Release => {
                        s.mapped = false;
                        J::Done
                    }
                    _ => return None,
                }
            }
            Timeout if s.waiter == J::Wait && !s.detaching && s.alive && !s.timed_out => {
                s.claim = false;
                s.timed_out = true;
                s.waiter = J::Idle;
            }
            RequestJoiner
                if s.main && !s.join_pending && matches!(s.worker, W::Check | W::Body) =>
            {
                s.join_pending = true
            }
            CancelJoin if s.waiter == J::Wait && !s.detaching && s.join_pending && s.alive => {
                s.claim = false;
                s.canceled_claim = true;
                s.waiter = J::Cancel;
            }
            ExitMain
                if s.main
                    && s.creator == C::Returned
                    && matches!(s.waiter, J::Idle | J::Done | J::Cancel) =>
            {
                if s.counted {
                    s.main = false;
                } else {
                    s.process = Process::MainExit;
                }
                if s.waiter == J::Cancel {
                    s.waiter = J::Done;
                }
            }
            _ => return None,
        }
        if s == *prev { None } else { Some(s) }
    }

    fn properties(&self) -> Vec<Property<Self>> {
        let mut props = vec![
            Property::always("no registered kernel access after unmap", |_, s: &State| {
                s.mapped || !s.key_registered
            }),
            Property::always("list and cleanup precede unmap", |_, s: &State| {
                s.mapped || (!s.listed && !s.tid && !s.diagnostic && !s.tls)
            }),
            Property::always("canceled join relinquished its claim", |_, s: &State| {
                s.waiter != Waiter::Cancel || !s.claim
            }),
            Property::always(
                "last exit retains its counted identity",
                |_, s: &State| match s.process {
                    Process::MainExit => s.main && !s.counted,
                    Process::WorkerExit => !s.main && s.counted && s.listed && s.tid,
                    Process::Running => true,
                },
            ),
        ];
        if !self.early_reap {
            props.extend([
                Property::<Self>::sometimes("reap and reuse", |_, s| {
                    s.joined == 2 && s.canceled_joined == 1 && s.drops == 2 && !s.mapped
                }),
                Property::<Self>::sometimes("detached old exit overlaps reuse", |_, s| {
                    s.mapped && s.old_exit
                }),
                Property::<Self>::sometimes("last worker", |_, s| s.process == Process::WorkerExit),
                Property::<Self>::sometimes("cancel claimed join", |_, s| s.canceled_claim),
            ]);
        }
        props
    }
}

fn reuse_schedule(model: &Life) -> String {
    use Action::*;
    let mut s = model.init_states().pop().unwrap();
    fn steps(model: &Life, s: &mut State, actions: &[Action]) {
        for &a in actions {
            *s = model
                .next_state(s, a)
                .unwrap_or_else(|| panic!("disabled {a:?}: {s:?}"));
        }
    }
    let mut trace = String::new();
    for n in 1..=2 {
        steps(
            model,
            &mut s,
            &[
                Allocate(false),
                Reserve,
                Clone,
                Publish,
                ReleaseGate,
                ReturnCreate,
                ChooseMode(Mode::Enabled),
            ],
        );
        assert!(!s.diagnostic && s.tls);
        trace += &format!("fresh {n}\n");
        steps(model, &mut s, &[SetDiagnostic]);
        trace += &format!("diagnostic {n}\n");
        if n == 1 {
            steps(model, &mut s, &[RequestWorker]);
            trace += &format!("cancel {n}\n");
        }
        steps(model, &mut s, &[Checkpoint]);
        if s.worker == Worker::Body {
            steps(model, &mut s, &[FinishBody]);
        }
        steps(model, &mut s, &[Join, WaitStep, Claim, WaitStep]);
        while s.worker != Worker::SysExit {
            steps(model, &mut s, &[WorkerStep]);
        }
        steps(
            model,
            &mut s,
            &[KernelExit, WaitStep, WaitStep, WaitStep, WaitStep],
        );
        assert_eq!((s.joined, s.drops, s.mapped), (n, n, false));
        let result = match s.outcome {
            Outcome::Canceled => "canceled",
            Outcome::Return => "returned",
            Outcome::None => panic!("missing join result"),
        };
        trace += &format!("joined {n} {result}\n");
    }
    trace
}

fn main() {
    let model = Life { early_reap: false };
    assert_eq!(reuse_schedule(&model), include_str!("../reuse.trace"));
    let t = std::time::Instant::now();
    let good = Life { early_reap: false }.checker().spawn_bfs().join();
    good.assert_properties();
    println!(
        "thread lifecycle: {} generated, {} distinct, depth {}, {:.2?}",
        good.state_count(),
        good.unique_state_count(),
        good.max_depth(),
        t.elapsed()
    );
    let wrong = Life { early_reap: true }.checker().spawn_bfs().join();
    let path = wrong
        .discovery("no registered kernel access after unmap")
        .expect("early reap was not refused")
        .into_vec();
    let [before, after] = path
        .windows(2)
        .find(|step| !step[1].0.mapped && step[1].0.key_registered)
        .expect("missing unmap with a registered clear-tid address")
    else {
        unreachable!()
    };
    assert_eq!(before.1, Some(Action::WaitStep));
    assert!(
        before.0.mapped
            && after.0.alive
            && after.0.worker == Worker::SysExit
            && after.0.phase == Phase::Exited
    );
    println!(
        "refused early reap: generation {} unmapped before kernel clear-tid",
        after.0.generation
    );
}
