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
    and summary["verified"] >= 89
    and summary["errors"] == 0
    and data["verus"]["commit"] == "c2ee7483d80a0141c54b29955b53c1b4f8774bf6"
):
    raise SystemExit(f"runtime arithmetic verification incomplete: {summary}")
required = {
    "open_args", "host_error_offset", "context_reuse", "refresh_window", "errno_from_raw", "argc_offset", "legacy_argv_offset", "aux_field", "phdr_shape", "phdr_kind", "image_address",
    "residue_sum", "residue_padding", "tls_plan", "tcb_envelope", "tcb_place",
    "privileged_image", "describe_static", "empty_aux", "aux_update", "guard_from_entropy", "wrap_result", "pid_word", "robust_words",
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
required_initial = {"environment_words", "startup", "lookup", "privilege_step"}
prefix_initial = "velc_runtime::auxv::"
missing.extend(name for name in sorted(required_initial) if prefix_initial + name not in actual)
adapters = Path(__file__).with_name("auxv.rs").read_text()
# The right to read each vector, its promise by the kernel, and one read each.
marked = r"#\[verifier::external_body\]\s*(?:#\[[^\]]+\]\s*)*(?:pub\(super\) )?(?:unsafe fn|tracked struct) (\w+)"
trusted = re.findall(marked, adapters)
if (trusted != ["Slots", "Pairs", "slots", "pairs", "present", "read_pair"] or adapters.count("external_body") != 6
        or adapters.count("assume_new") != 2):
    raise SystemExit("unexpected trusted boundary in initial stack scan")
prefix_env = "velc_runtime::environment::"
required_env = {"name_bytes", "compare", "search", "advance"}
missing.extend(name for name in sorted(required_env) if prefix_env + name not in actual)
src=Path(__file__).with_name("environment.rs").read_text()
adapters=re.findall(marked,src)
if (adapters != ["Text", "Vector", "string", "environ", "read_byte", "record"] or src.count("external_body") != 6
        or src.count("assume_new") != 2):
    raise SystemExit("unexpected trust adapter in environment lookup")
missing.extend(name for name in ("define", "place", "offset", "next", "reclaim", "select")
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
