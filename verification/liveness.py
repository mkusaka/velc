#!/usr/bin/env python3
"""Verify the proofs that a waiting thread gets on (verification/liveness).

usage: liveness.py --verus DIR --tla DIR --out DIR [--jobs N] [MODEL ...]

A model uses the state and the steps that the shipped code is verified to
perform, and proves a temporal property with the verus-tla library. DIR of
--tla is the pinned source of that library, which tools/aarch64/refs.sh
fetches. It is verified here too; a run with the same --out uses the result
again. Each wrong version in ROWS must fail to verify.
"""
import argparse
import concurrent.futures as futures
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[1]
HERE = "verification/liveness"
VERUS = "fb5279106582f89d3b3124a4650f55c31780443c"
TLA = "ff97d67bd2dd1e3f277dbf182d4c907aa7b0eee8"
LIBRARY_ITEMS = 145
# Model: the least number of verified items.
MODELS = {"sem": 15, "lock": 11, "crowd": 13, "mutex": 12, "door": 32, "once": 12, "rwlock": 14, "vm": 12,
          "barrier_round": 16, "lock_calls": 14}
# Model, file, right, wrong.
ROWS = [
    # A post on a marked semaphore need not wake anybody.
    ("sem", "crates/velc-sem/src/steps.rs", "    &&& a.v >= mark() ==> wake != 0\n", ""),
    # A thread sleeps whatever the value is.
    ("sem", "crates/velc-sem/src/steps.rs", "a.v == mark() && b == Room { asleep", "b == Room { asleep"),
    # A wakeup that is due may never happen.
    ("sem", f"{HERE}/sem.rs", "wake_one().weak_fairness(()).and(wake_all()", "wake_all().weak_fairness(()).and(wake_all()"),
    # A thread that was not woken takes a token and nobody counts it.
    ("sem", "crates/velc-sem/src/steps.rs", "a.v - 1) as u32, taken: a.taken + 1,", "a.v - 1) as u32,"),
    # A shipped history may contain what is no step of the model.
    ("sem", "crates/velc-sem/src/steps.rs", "0 <= i < h.len() - 1 ==> step(#[trigger] h[i], h[i + 1])",
     "0 <= i < h.len() - 2 ==> step(#[trigger] h[i], h[i + 1])"),
    # It may begin with sleeping threads.
    ("sem", "crates/velc-sem/src/steps.rs", "    &&& start(h[0], initial)\n", ""),
    # A woken thread may never run.
    ("sem", f"{HERE}/sem.rs", ".and(look().weak_fairness(()))", ""),
    # A woken thread takes the lock without the mark for the others.
    ("lock", "crates/velc-lock/src/steps.rs", "b == Room { v: awaited(), awake", "b == Room { v: owned(), awake"),
    # A release forgets the mark.
    ("lock", "crates/velc-lock/src/steps.rs", "one: a.one + if a.v == awaited() { 1nat } else { 0 }", "one: a.one"),
    # A shipped history may contain what is no step of the model.
    ("lock", "crates/velc-lock/src/history.rs", "0 <= i < h.len() - 1 ==> (#[trigger] h[i]).step(h[i + 1])",
     "0 <= i < h.len() - 2 ==> (#[trigger] h[i]).step(h[i + 1])"),
    # It may begin with sleeping threads.
    ("lock", "crates/velc-lock/src/history.rs", "    &&& h[0].start()\n", ""),
    # The owner may keep the lock for ever.
    ("lock", f"{HERE}/lock.rs", ".and(release().weak_fairness(()))", ""),
    # A quiescent caller can stall without release, wake, retry or named admission.
    ("lock_calls", f"{HERE}/lock_calls.rs", ".and(generalized_weak_fairness(busy(), release_call()))", ""),
    ("lock_calls", f"{HERE}/lock_calls.rs", ".and(generalized_weak_fairness(owes(), pay_wake()))", ""),
    ("lock_calls", f"{HERE}/lock_calls.rs", ".and(generalized_weak_fairness(retry_enabled(), retry_call()))", ""),
    ("lock_calls", f"{HERE}/lock_calls.rs", ".and(generalized_weak_fairness(can_claim(id), claim_call(id)))", ""),
    # The last owner forgets the mark.
    ("crowd", "crates/velc-lock/src/crowd_steps.rs", "all: a.all + if a.now.mark && !mark { 1nat } else { 0 }", "all: a.all"),
    # The work is done, and a thread begins it again.
    ("crowd", "crates/velc-lock/src/crowd_steps.rs", "    &&& !a.now.done && a.now.sole == 0", "    &&& a.now.sole == 0"),
    # A shipped history may contain what is no step of the model.
    ("crowd", "crates/velc-lock/src/history.rs", "0 <= i < h.len() - 1 ==> (#[trigger] h[i]).step(h[i + 1])",
     "0 <= i < h.len() - 2 ==> (#[trigger] h[i]).step(h[i + 1])"),
    # A thread that owes a wakeup may never run.
    ("crowd", f"{HERE}/crowd.rs", ".and(wake().weak_fairness(()))", ""),
    # Demand may stay unserved, a callback may never finish, or its wake is lost.
    ("once", f"{HERE}/once.rs", ".and(start().weak_fairness(()))", ""),
    ("once", f"{HERE}/once.rs", ".and(end(true).weak_fairness(()))", ""),
    ("once", f"{HERE}/once.rs", ".and(wake().weak_fairness(()))", ""),
    # An owner keeps its part, or no contender attempts an idle lock.
    ("rwlock", f"{HERE}/rwlock.rs", ".and(generalized_weak_fairness(busy(), release()))", ""),
    ("rwlock", f"{HERE}/rwlock.rs", ".and(generalized_weak_fairness(free(), acquire()))", ""),
    # Without these fairness premises a quiescent VM wait can stall.
    ("vm", f"{HERE}/vm.rs", ".and(leave().weak_fairness(()))", ""),
    ("vm", f"{HERE}/vm.rs", ".and(wake().weak_fairness(()))", ""),
    ("vm", f"{HERE}/vm.rs", ".and(read_zero(seen).weak_fairness(()))", ""),
    # Completed demand must not oblige a second observation on an idle suffix.
    ("vm", f"{HERE}/vm.rs", "s.zero_reads == seen && s.inside == 0 && s.asleep == 0", "s.inside == 0 && s.asleep == 0"),
    # A filled barrier never publishes its phase, wakes sleepers, or drains its count.
    ("barrier_round", f"{HERE}/barrier_round.rs", ".and(fill().weak_fairness(()))", ""),
    ("barrier_round", f"{HERE}/barrier_round.rs", ".and(prepare().weak_fairness(()))", ""),
    ("barrier_round", f"{HERE}/barrier_round.rs", ".and(publish().weak_fairness(()))", ""),
    ("barrier_round", f"{HERE}/barrier_round.rs", ".and(wake_phase().weak_fairness(()))", ""),
    ("barrier_round", f"{HERE}/barrier_round.rs", ".and(leave().weak_fairness(()))", ""),
    ("barrier_round", f"{HERE}/barrier_round.rs", ".and(wake_leaving().weak_fairness(()))", ""),
    ("barrier_round", f"{HERE}/barrier_round.rs", ".and(read_empty(seen).weak_fairness(()))", ""),
    # The owner looks at the mark only.
    ("mutex", "crates/velc-wait/src/mutex_steps.rs", "if a.mark || !a.sure { 1nat }", "if a.mark { 1nat }"),
    # A thread sleeps although the word has no mark.
    ("mutex", "crates/velc-wait/src/mutex_steps.rs", "    a.mark && a.up > 0 && b", "    a.up > 0 && b"),
    # A release never wakes anybody.
    ("mutex", "crates/velc-wait/src/mutex_steps.rs", "one: a.one + if a.mark || !a.sure { 1nat } else { 0 }", "one: a.one"),
    # A shipped history may contain what is no step of the model.
    ("mutex", "crates/velc-lock/src/history.rs", "0 <= i < h.len() - 1 ==> (#[trigger] h[i]).step(h[i + 1])",
     "0 <= i < h.len() - 2 ==> (#[trigger] h[i]).step(h[i + 1])"),
    ("mutex", f"{HERE}/mutex.rs", ".and(take().weak_fairness(()))", ""),
    # The last thread does not wake the one that waits.
    ("door", "crates/velc-wait/src/cond_steps.rs", "one: a.one + if a.left == 1 { 1nat } else { 0 }", "one: a.one"),
    # The thread sleeps although the door is open.
    ("door", "crates/velc-wait/src/cond_steps.rs", "    a.left > 0 && a.asleep == 0 && b == Door { asleep", "    a.asleep == 0 && b == Door { asleep"),
    # More threads get a part all the time.
    ("door", "crates/velc-wait/src/cond_steps.rs", "a.left > 0 && a.asleep == 0 && b == Door { left: a.left + 1", "a.left > 0 && b == Door { left: a.left + 1"),
    # Somebody never does its part.
    ("door", f"{HERE}/door.rs", ".and(part().weak_fairness(()))", ""),
    # A sealed signal can still admit more leavers, or a woken caller never reclaims its loan.
    ("door", "crates/velc-wait/src/cond_steps.rs", "..a } && a.collecting", "..a }"),
    ("door", f"{HERE}/door.rs", ".and(resume().weak_fairness(()))", ""),
    ("door", f"{HERE}/door.rs", ".and(reclaim().weak_fairness(()))", ""),
    ("door", f"{HERE}/door.rs", ".and(always(counted().implies(ready_fair(n))))", ""),
    # A shipped history may contain what is no step of the model.
    ("door", "crates/velc-lock/src/history.rs", "0 <= i < h.len() - 1 ==> (#[trigger] h[i]).step(h[i + 1])",
     "0 <= i < h.len() - 2 ==> (#[trigger] h[i]).step(h[i + 1])"),
]


# These mutants must reach and fail the affected fairness obligation.
EXPECTED_FAILURES = {
    ("door", "..a } && a.collecting"): ("precondition not satisfied", "part().wf1((), spec, after, sealed(k), sealed((k - 1) as nat));"),
    ("door", ".and(resume().weak_fairness(()))"): ("precondition not satisfied", "resume().wf1((), spec, after, pending_return, idle);"),
    ("door", ".and(reclaim().weak_fairness(()))"): ("precondition not satisfied", "reclaim().wf1((), spec, after, pending_read, done);"),
    ("door", ".and(always(counted().implies(ready_fair(n))))"): ("assertion failed", "assert(always(can_ring).satisfied_by(e));"),
    ("lock_calls", ".and(generalized_weak_fairness(busy(), release_call()))"): ("assertion failed", "assert(always(lift_state(busy())).implies(eventually(lift_action(release_call()))).satisfied_by(t));"),
    ("lock_calls", ".and(generalized_weak_fairness(owes(), pay_wake()))"): ("assertion failed", "assert(always(lift_state(owes())).implies(eventually(act)).satisfied_by(m));"),
    ("lock_calls", ".and(generalized_weak_fairness(retry_enabled(), retry_call()))"): ("assertion failed", "assert(always(lift_state(retry_enabled())).implies(eventually(act)).satisfied_by(m));"),
    ("lock_calls", ".and(generalized_weak_fairness(can_claim(id), claim_call(id)))"): ("assertion failed", "assert(always(lift_state(can_claim(id))).implies(eventually(act)).satisfied_by(m));"),
    ("once", ".and(start().weak_fairness(()))"): ("precondition not satisfied", "start().wf1((), spec, next_once(), idle(), running());"),
    ("once", ".and(end(true).weak_fairness(()))"): ("precondition not satisfied", "end(true).wf1((), spec, next, running(), done());"),
    ("once", ".and(wake().weak_fairness(()))"): ("precondition not satisfied", "wake().wf1((), spec, next, due, drained());"),
    ("rwlock", ".and(generalized_weak_fairness(busy(), release()))"): ("assertion failed", "assert(always(p).implies(eventually(r)).satisfied_by(t));"),
    ("rwlock", ".and(generalized_weak_fairness(free(), acquire()))"): ("assertion failed", "assert(always(p).implies(eventually(a)).satisfied_by(t));"),
    ("vm", ".and(leave().weak_fairness(()))"): ("precondition not satisfied", "leave().wf1((), spec, steady(), held(n, seen), held((n - 1) as nat, seen));"),
    ("vm", ".and(wake().weak_fairness(()))"): ("precondition not satisfied", "wake().wf1((), spec, steady(), due, ready(seen));"),
    ("vm", ".and(read_zero(seen).weak_fairness(()))"): ("precondition not satisfied", "read_zero(seen).wf1((), spec, steady(), pending, observed_after(seen));"),
    ("vm", "s.zero_reads == seen && s.inside == 0 && s.asleep == 0"): ("precondition not satisfied", "once_then_idle(e, read_zero(0), 5);"),
    ("barrier_round", ".and(fill().weak_fairness(()))"): ("precondition not satisfied", "fill().wf1((), spec, next::<Cycle>(), full(epoch), p);"),
    ("barrier_round", ".and(prepare().weak_fairness(()))"): ("precondition not satisfied", "prepare().wf1((), spec, next::<Cycle>(), p, q);"),
    ("barrier_round", ".and(publish().weak_fairness(()))"): ("precondition not satisfied", "publish().wf1((), spec, next::<Cycle>(), q, reached(epoch));"),
    ("barrier_round", ".and(wake_phase().weak_fairness(()))"): ("precondition not satisfied", "wake_phase().wf1((), spec, next::<Cycle>(), pending, done);"),
    ("barrier_round", ".and(leave().weak_fairness(()))"): ("precondition not satisfied", "leave().wf1((), spec, next::<Cycle>(), left(epoch, k), left(epoch, (k - 1) as nat));"),
    ("barrier_round", ".and(wake_leaving().weak_fairness(()))"): ("precondition not satisfied", "wake_leaving().wf1((), spec, quiet(seen), asleep, ready);"),
    ("barrier_round", ".and(read_empty(seen).weak_fairness(()))"): ("precondition not satisfied", "read_empty(seen).wf1((), spec, quiet(seen), pending, done);"),
}


def verify(verus, source, *options, cwd=ROOT):
    run = subprocess.run([f"{verus}/verus", "--output-json", "--crate-type=lib", "--edition", "2021", *options, source],
                         cwd=cwd, text=True, capture_output=True, env={**os.environ, "VERUS_Z3_PATH": f"{verus}/z3"})
    try:
        report = json.loads(run.stdout)
        result = report["verification-results"]
    except (ValueError, KeyError):
        raise SystemExit(f"{source}: no result\n{run.stderr[-3000:]}")
    if report["verus"]["commit"] != VERUS:
        raise SystemExit("unknown verifier version")
    good = run.returncode == 0 and result["success"] and not result["errors"]
    return good, result.get("verified", 0), result.get("errors", 0), run.stderr


def main():
    cli = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    cli.add_argument("--verus", required=True)
    cli.add_argument("--tla", required=True, type=pathlib.Path)
    cli.add_argument("--out", required=True, type=pathlib.Path)
    cli.add_argument("--jobs", type=int, default=4)
    cli.add_argument("models", nargs="*")
    args = cli.parse_args()
    unknown = sorted(set(args.models) - MODELS.keys())
    if unknown:
        cli.error("unknown liveness model(s): " + ", ".join(unknown))
    git = ["git", "-C", str(args.tla)]
    head = subprocess.run([*git, "rev-parse", "HEAD"], text=True, capture_output=True, check=True).stdout.strip()
    dirty = subprocess.run([*git, "status", "--porcelain"], text=True, capture_output=True, check=True).stdout
    if head != TLA or dirty:
        raise SystemExit("--tla is not the pinned source")
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    rlib, vir = out / f"libverus_temporal_logic-{TLA[:12]}.rlib", out / f"verus_temporal_logic-{TLA[:12]}.vir"
    if not vir.exists():
        trusted = [str(p) for p in (args.tla / "src").glob("*.rs")
                   if re.search(r"external_body|\b(assume|admit|axiom|assume_specification)\b", p.read_text())]
        if trusted:
            raise SystemExit(f"the library assumes something: {trusted}")
        good, verified, errors, log = verify(
            args.verus, "src/lib.rs", "--crate-name", "verus_temporal_logic", "--compile", "--export", str(vir) + ".new",
            "-o", str(rlib), cwd=args.tla)
        if not good or verified < LIBRARY_ITEMS:
            raise SystemExit(f"verus-tla: {verified} verified, {errors} errors\n{log[-3000:]}")
        os.replace(str(vir) + ".new", vir)
        print(f"verus-tla: {verified} verified")
    library = ["--extern", f"verus_temporal_logic={rlib}", "--import", f"verus_temporal_logic={vir}"]
    models = args.models or list(MODELS)
    bad = 0

    def model(name):
        text = (ROOT / HERE / f"{name}.rs").read_text() + (ROOT / HERE / "begin.rs").read_text()
        if re.search(r"external_body|\b(assume|admit|axiom|assume_specification)\s*\(", text):
            return name, "assumes something"
        good, verified, errors, log = verify(args.verus, f"{HERE}/{name}.rs", *library)
        print(f"{name}: {verified} verified, {errors} errors")
        return name, None if good and verified >= MODELS[name] else log[-3000:] or "fewer items than expected"

    def wrong(row):
        name, file, right, bad_text = row
        with tempfile.TemporaryDirectory(prefix="liveness-") as scratch:
            tree = pathlib.Path(scratch)
            shutil.copytree(ROOT / HERE, tree / HERE)
            crates = ("lock", "thread_sync_extra") if name == "barrier_round" else ("lock", "sem", "wait")
            for crate in crates:
                shutil.copytree(ROOT / f"crates/velc-{crate}/src", tree / f"crates/velc-{crate}/src")
            text = (tree / file).read_text()
            if text.count(right) != 1:
                return row, "stale row"
            (tree / file).write_text(text.replace(right, bad_text))
            good, _, errors, log = verify(args.verus, f"{HERE}/{name}.rs", *library, cwd=tree)
            if good or not errors:
                return row, "accepted or not compiled: " + log[-1000:]
            if (name, right) in EXPECTED_FAILURES:
                diagnostic, expected = EXPECTED_FAILURES[name, right]
                if diagnostic not in log or expected not in log:
                    return row, "expected " + diagnostic + " at " + expected + "\n" + log[-2000:]
                print(f"{name}: omission of {right} refused at {expected}")
            return row, None

    rows = [r for r in ROWS if r[0] in models]
    with futures.ThreadPoolExecutor(args.jobs) as pool:
        checks = [pool.submit(model, m) for m in models] + [pool.submit(wrong, r) for r in rows]
        for check in checks:
            what, problem = check.result()
            if problem:
                bad += 1
                print(f"FAIL {what}: {problem}")
    print(f"{len(models)} models, {len(rows)} wrong versions, {bad} failed")
    return bool(bad)


if __name__ == "__main__":
    sys.exit(main())
