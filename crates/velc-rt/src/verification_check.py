#!/usr/bin/env python3
"""Fail closed if this static binary wasn't checked under the pinned verifier."""
import json
import re
import sys
from pathlib import Path

file = Path(sys.argv[1])
data = json.loads(file.read_text())
summary = data["verification-results"]
if not (
    summary["success"]
    and summary["is-verifying-entire-crate"]
    and not summary["encountered-error"]
    and not summary["encountered-vir-error"]
    and summary["verified"] >= 80
    and summary["errors"] == 0
    and data["verus"]["commit"] == "c2ee7483d80a0141c54b29955b53c1b4f8774bf6"
):
    raise SystemExit(f"runtime arithmetic verification incomplete: {summary}")
required = {
    "open_args", "host_error_offset", "errno_from_raw", "argc_offset", "legacy_argv_offset", "phdr_shape", "phdr_kind", "image_address",
    "residue_sum", "residue_padding", "tls_plan", "tcb_envelope", "tcb_place",
    "privileged_image", "describe_static", "guard_from_entropy", "wrap_result", "pid_word", "robust_words",
}
actual = set(data["func-details"])
prefix = "velc_runtime::startup_checks::"
missing = sorted(name for name in required if prefix + name not in actual)
required_exit = {
    "quick_push", "quick_pop", "quick_lifo", "wake_exit_waiter", "begin", "first_slot", "register", "drain", "push_to_block",
    "push_to_new_block", "drop_empty_block", "pop_before_callback",
    "register_during_callback",
}
prefix_exit = "velc_runtime::exit_plan::"
missing.extend(name for name in sorted(required_exit) if prefix_exit + name not in actual)
missing.extend(name for name in ("define", "place", "reclaim")
               if "velc_runtime::dynamic_tls::"+name not in actual)
if "velc_runtime::runtime::program_name::basename" not in actual:
    missing.append("startup program-name basename")
missing.extend(name for name in ("start_fields", "exit_fields")
               if "velc_runtime::cancel_state::"+name not in actual)
if missing:
    raise SystemExit(f"missing runtime verification items: {missing}")
sources = [Path(__file__).with_name(f) for f in ("startup_checks.rs", "exit_plan.rs", "program_name.rs")]
code = re.sub(r"//[^\n]*", "", "\n".join(s.read_text() for s in sources))
if re.search(r"(?:external_body|\b(?:admit|assume|assume_specification|axiom)\s*[(<\[])", code):
    raise SystemExit("unexpected assumption or external body in pure startup checks")
print(f"Runtime arithmetic Verus {data['verus']['version']}: {summary['verified']} verified, 0 errors")
