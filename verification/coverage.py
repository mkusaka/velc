#!/usr/bin/env python3
"""Check the proof ledger against this build; never promote it to full ABI status."""
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
from boundary import inspect
from components import CRATES, RELEASE, PROFILE
from symbol_origins import audit as audit_origins


def check(ok, message):
    if not ok:
        raise ValueError(message)


def load(path):
    return json.loads(path.read_text())


def reports(stage):
    linked = stage / "libvelc-units.a"
    members = subprocess.check_output(["ar", "t", linked], text=True).splitlines()
    check(members == [item[3] for item in RELEASE.values()], f"unexpected archive order or members: {members}")
    names, records = set(), {}
    link_map = (stage/"interpreter.map").read_text()
    for crate, (file, emitted, normal, member) in PROFILE.items():
        report = load(stage / file)
        summary = report["verification-results"]
        check(summary.get("success") and summary["is-verifying-entire-crate"] and not summary["errors"]
              # static.py knows how much is proved in a crate, and some have only trusted functions.
              and (summary["verified"] > 0 or crate in CRATES), f"incomplete verification: {crate}")
        names.update(f for f in report["func-details"] if f.startswith(crate + "::"))
        code = (stage / emitted).read_bytes()
        check(code and code == (stage / normal).read_bytes(),
              f"proof/compiler object differs for {crate}")
        if crate in RELEASE:
            check(code == subprocess.check_output(["ar", "p", linked, member]),
                  f"linked archive object differs for {crate}")
            check(f"libvelc-units.a({member})" in link_map, f"interpreter lacks {member}")
        else:
            check("LOAD " + str(stage / emitted) in link_map, f"unlinked interpreter input: {emitted}")
        records[crate] = {"member": member if crate in RELEASE else None,
                          "interpreter_object": emitted, "sha256": sha256(code).hexdigest(),
                          "verus_units": summary["verified"], "errors": summary["errors"]}
    return names, records


def file_for(name):
    crate, *path = name.split("::")
    if crate == "velc" and path[0] == "extent":
        return "crates/velc-ffi/src/extent.rs"
    if crate == "velc":
        project = {"memory": "mem", "strings": "string", "ctype": "ctype", "sort": "sort", "integer": "integer", "path": "path", "math": "math", "fnmatch": "fnmatch"}[path.pop(0)]
    else:
        project = {"velc_runtime": "rt"}.get(crate, crate.removeprefix("velc_"))
    if project == "string" and path[:2] == ["verified_find", "wide_two_way"]:
        return "crates/velc-string/src/wide_two_way.rs"
    if crate=="velc_mb" and len(path)>2 and path[0]=="multibyte" and path[1] in {"locale_ext","uchar"}: path.pop(0)
    if crate=="velc_mb" and path[0]=="multibyte": path[0]="lib"
    if project in {"cryptmd5", "cryptsha256", "cryptsha512"} and path[0] in {"common", "digest", "sha"}:
        return f"crates/velc-crypt/src/{path[0]}.rs"
    if crate == "velc_runtime" and path[0] == "runtime": path[0] = "lib"
    if crate == "velc_thread" and path[:2] == ["rwlock", "state"]:
        return "crates/velc-thread/src/rwlock/state.rs"
    if crate == "velc_math" and path[:2] in (["float32", "powf"], ["trig32", "tanf"]):
        return f"crates/velc-math/src/{path[0]}/{path[1]}.rs"
    if crate == "velc_bytes" and path[0] == "environment":
        return "crates/velc-bytes/src/fenv.rs"
    if crate=="velc_wintparse" and path[0]=="scanner":
        return "crates/velc-intparse/src/scanner.rs"
    if crate=="velc_scan" and path[:2]==["scanner","wide_bytes"]: path.pop(0)
    if crate=="velc_scan" and path[0]=="scanner": path[0]="lib"
    if crate=="velc_strtod" and path[:2]==["limbs","words"]:
        return "crates/velc-strtod/src/ring_words.rs"
    if crate=="velc_strtod" and path[:3]==["float_parse","binary80","workspace"]:
        return "crates/velc-strtod/src/decimal_workspace.rs"
    if crate=="velc_strtod" and len(path)>2 and path[0]=="float_parse" and path[1] in {"binary80", "hex"}:
        return f"crates/velc-strtod/src/{path[1]}.rs"
    if crate=="velc_strtod" and path[:2]==["float_parse","wide_source"]: path.pop(0)
    if crate=="velc_strtod" and path[0]=="float_parse": path[0]="lib"
    if crate=="velc_stdio" and path[:3]==["stdio","wide_print","wide_positional"]: del path[:2]
    if crate=="velc_stdio" and len(path)>2 and path[0]=="stdio" and path[1] in {"arguments","pos_printf","narrow_wide","monetary"}: path.pop(0)
    if crate=="velc_stdio" and path[:2]==["stdio","wide_scan"]: path.pop(0)
    if crate=="velc_stdio" and path[:2]==["stdio","wide_print"]: path.pop(0)
    if crate=="velc_stdio" and path[:1]==["streams"] and len(path)>2 and path[1] in {"popen","memstream","wide_streams","perror","stdio_ext","cookie","err"}: path.pop(0)
    if crate=="velc" and project=="string" and path[:2]==["wide","wide_ops"]: path.pop(0)
    if crate=="velc" and project=="string" and path[:2]==["wide","column_width"]: path[:2]=["width"]
    if crate=="velc" and project=="path" and path[0]=="scans": project="bytes"
    if crate=="velc" and project=="math" and len(path)==1: return "crates/velc-math/src/core.rs"
    module = path[0] if len(path) > 1 else ("lib" if crate == "velc" or crate in CRATES else "standalone")
    return f"crates/velc-{project}/src/{module}.rs"


def full_name(raw):
    # The shared math module still belongs to core; use the full crate name for its new neighbour.
    if raw.startswith("velc_math::"):
        return raw
    return ("velc::" if raw.startswith(("memory::", "strings::", "extent::", "ctype::", "sort::", "integer::", "path::", "math::", "fnmatch::")) else "velc_") + raw


CONFQUERY_ADAPTERS = ("getpagesize", "pathconf", "fpathconf", "confstr")

# Verified entries whose name in the ABI is not that of the function; the plain name is a weak alias.
EXPORTED = {"velc::strings::compatibility::strcoll_l": "__strcoll_l", "velc::strings::wide::wcscoll_l": "__wcscoll_l",
            "velc::strings::wide::wcsxfrm_l": "__wcsxfrm_l",
            "velc::strings::compatibility::strxfrm_l": "__strxfrm_l"}
STDIO_EXT_MODULE = "velc_stdio::streams::stdio_ext"
STDIO_EXT_ADAPTERS = ("__fsetlocking", "__freadable", "__fwritable", "__flbf", "__fbufsize",
                      "__fpending", "__freadahead", "__freading", "__fwriting",
                      "__freadptr", "__freadptrinc", "__fseterr", "__fpurge", "setbuffer", "setlinebuf")


def validate(known):
    groups = load(ROOT / "verification/coverage.json")
    missing = sorted({full_name(a) for g in groups for a in g["anchors"]} - known)
    check(not missing, "missing proof anchor " + ", ".join(missing))
    expected = {k: set((ROOT / "abi/musl" / (k + ".txt")).read_text().split())
                for k in ("static", "dynamic")}
    symbols = {}
    for group in groups:
        check(all(group[p].strip() for p in ["property", "trust", "remaining"]), "empty ledger text")
        check(all(arch in {"aarch64", "x86_64"} and isinstance(note, str) and note.strip()
                  for arch, note in group.get("remaining_by_target", {}).items()), "invalid target result note")
        check(all(symbol in group["symbols"] and isinstance(note, str) and note.strip()
                  for symbol, note in group.get("termination_scope", {}).items()), "invalid termination scope note")
        check(group["classification"] == ("checked-logic" if group["anchors"] else "unverified"),
              f"classification contradicts witnesses: {group['symbols']}")
        anchors = [full_name(a) for a in group["anchors"]]
        for name in anchors:
            path = file_for(name)
            method = name.split("::")[-1]
            source = (ROOT / path).read_bytes()
            # From the source, so that a file without a pin yet can be proved too; boundary.py compares the pins.
            check(method not in inspect(path, source).get("external_bodies", []),
                  f"external body used as verified logic: {name}")
            source = source.decode()
            check(re.search(r"(?m)^\s*(?:pub(?:\([^)]+\))?\s+)?(?:(?:unsafe|const|proof)\s+)?"
                            r'(?:extern\s+"C"\s+)?fn\s+' + re.escape(method) + r'\b', source),
                  f"not a reviewed non-specification definition: {name}")
        for symbol in group["symbols"]:
            check(symbol not in symbols, f"duplicate ledger row for {symbol}")
            surfaces = [s for s, names in expected.items() if symbol in names]
            # Named entry points are not assigned to weak aliases solely by
            # resolving addresses. Alias metadata is a separate ELF property.
            direct = [k for k in sorted(known) if EXPORTED.get(k, k.split("::")[-1]) == symbol
                      and k.removeprefix("velc::").split("::")[:-1] in
                      (["velc_runtime", "runtime"], ["velc_c", "complex"], ["velc_c", "signal"], ["memory"], ["memory", "extra"],
                       ["strings"], ["strings", "compatibility"], ["strings", "extended"], ["strings", "wide"], ["ctype"], ["integer"], ["path"], ["velc_c", "setjmp"], ["velc_c", "string"], ["velc_c", "wchar"], ["velc_c", "pthread"], ["velc_c", "stdlib"], ["velc_intparse"], ["velc_wintparse"],
                       ["strings", "wide", "column_width"], ["velc_sysadmin"], ["velc_thread_sync_extra"], ["velc_thread_meta"], ["velc_avl"], ["velc_aio"],
                       ["velc_thread_meta", "reference_disposition"])]
            confquery = f"velc_confquery::{symbol}"
            if symbol in CONFQUERY_ADAPTERS and confquery in known:
                direct.append(confquery)
            if symbol in ("pthread_mutex_init", "mtx_init"):
                module = "velc_wait::c11" if symbol == "mtx_init" else "velc_wait"
                if f"{module}::{symbol}" in known:
                    direct.append(f"{module}::{symbol}")
            if symbol == "grantpt" and "velc_termios::grantpt" in known:
                direct.append("velc_termios::grantpt")
            stream_query = f"{STDIO_EXT_MODULE}::{symbol}"
            if symbol in STDIO_EXT_ADAPTERS and stream_query in known:
                direct.append(stream_query)
            if symbol == "localeconv" and "velc_mb::multibyte::locale_ext::localeconv" in known:
                direct.append("velc_mb::multibyte::locale_ext::localeconv")
            if symbol in ("vsnprintf", "vsprintf") and f"velc_stdio::stdio::{symbol}" in known:
                direct.append(f"velc_stdio::stdio::{symbol}")
            # The stream entries themselves; any aliases are checked in the ELF.
            if symbol in ("fgetc", "fputc", "getc", "getc_unlocked", "putc", "__fmodeflags", "setvbuf", "setbuf") and f"velc_stdio::streams::{symbol}" in known:
                direct.append(f"velc_stdio::streams::{symbol}")
            symbols[symbol] = {
                "surfaces": surfaces, "classification": group["classification"],
                "named_adapter_in_verus": direct, "anchors": anchors,
                "property": group["property"], "not_proved": group["trust"],
                "next_proof": group["remaining"],
            }
    check(set(symbols) == expected["static"] | expected["dynamic"],
          "coverage mismatch: " + str(sorted(set(symbols) ^ (expected["static"] | expected["dynamic"]))))
    return dict(sorted(symbols.items()))


def main():
    stage = Path(sys.argv[1])
    known, records = reports(stage)
    symbols = validate(known)
    # An entry of a module that the list of adapters does not name would show none.
    for module, symbol in (("velc::strings", "strrchr"), ("velc::strings::compatibility", "rindex"), ("velc::strings::extended", "strstr"),
                           ("velc::strings::wide", "wcslen"), ("velc::strings::wide::column_width", "wcswidth"),
                           *(("velc_confquery", name) for name in CONFQUERY_ADAPTERS),
                           ("velc_sysadmin", "issetugid"), ("velc_thread_sync_extra", "pthread_barrier_init"),
                           ("velc_thread_sync_extra", "pthread_spin_unlock"), ("velc_thread_meta", "pthread_getcpuclockid"),
                           ("velc_thread_meta", "__sched_cpucount"),
                           ("velc_thread_meta::reference_disposition", "pthread_setconcurrency"),
                           ("velc_aio", "aio_error"), ("velc_aio", "aio_return"), ("velc_termios", "grantpt"),
                           ("velc_mb::multibyte::locale_ext", "localeconv"), ("velc_c::stdlib", "rand"),
                           ("velc_wait", "pthread_mutex_init"), ("velc_wait::c11", "mtx_init"),
                           ("velc_stdio::streams", "fgetc"), ("velc_stdio::streams", "fputc"), ("velc_stdio::streams", "getc"),
                           ("velc_stdio::streams", "getc_unlocked"), ("velc_stdio::streams", "putc"),
                           ("velc_stdio::streams", "__fmodeflags"), ("velc_avl", "tsearch"),
                           ("velc_stdio::streams", "setvbuf"), ("velc_stdio::streams", "setbuf"),
                           *((STDIO_EXT_MODULE, symbol) for symbol in STDIO_EXT_ADAPTERS)):
        check(symbols[symbol]["named_adapter_in_verus"] == [f"{module}::{symbol}"], f"no verified adapter named for {symbol}")
    for name, symbol in EXPORTED.items():
        alias = name.split("::")[-1]
        check(symbols[symbol]["named_adapter_in_verus"] == [name] and not symbols[alias]["named_adapter_in_verus"],
              f"the verified adapter of {symbol} is not named there alone")
    audit_origins(stage, symbols, records)
    # Loss of one anchor must not be hidden by constant summary counts.
    probe = "velc::strings::verified_find::right_skip"
    try:
        validate(known - {probe})
    except ValueError as exc:
        check(str(exc) == f"missing proof anchor {probe}", f"unexpected negative result: {exc}")
    else:
        raise ValueError("proof ledger accepted missing witness")
    counts = dict(Counter(item["classification"] for item in symbols.values()))
    report = {
        "schema": 2,
        "entry_origin_scope": ("Live archive definitions and independently matched link-map section, linked ELF address and metadata. "
                               "Sharing an object with a proof witness is not a call-graph or end-to-end proof."),
        "meaning": ("Tags identify participating logic, not verified C functions. "
                    "The proof ledger has no category for a completely verified exported function. "
                    "Unverified means no machine-checked logic claimed at this symbol."),
        "objects": records, "counts": counts,
        "hosted_primitive_dso_objects": ["velc.o","hosted-fnmatch.o"],
        "owned_interpreter_inputs": ["ldso.o", "libvelc-units.a"], "symbols": symbols,
    }
    (stage / "proof-ledger.json").write_text(json.dumps(report, indent=2) + "\n")
    print(f"PASS proof ledger: {len(symbols)} names, {len(RELEASE)} matched archive objects plus interpreter; "
          "missing-anchor control rejected")


if __name__ == "__main__":
    try:
        main()
    except ValueError as exc:
        raise SystemExit(str(exc))
