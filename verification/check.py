#!/usr/bin/env python3
"""Fail closed on a verifier error, partial run, changed trust list or missing core.

usage: check.py VERIFICATION.json | --trust   (--trust: the trust list only)
"""
import json
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[1]
# A review tripwire, not a proof that unannotated code is verified. In
# particular the raw instruction wrappers (except the proved mask composers) and C adapters are outside the verus! regions.
TRUST = {
    "mem": {"platform", "associate"},
    "wide": {"view","read","write"},
    "wide_ops": {"capture","put","slot_get","slot_put"},
    "verified_scan": {"observe"},
    "verified_find": {"observe"},
    "sort": {"raw_search_compare", "raw_compare", "swap_word"},
    "fnmatch": {"observed"},
    "integer": {"copy_pair"},
    "path": {"literal"},
    "scans": {"model", "read", "fill_byte"},
    "verified_copy": {"observe", "put", "put_zeros", "pointer_slot_get", "pointer_slot_put"},
    "extra": {"store_barrier"},
    "transfer": {"pair", "disjoint_rep", "fixed"},
    "fill": {"pair", "fill_rep"},
    "compare": {"read_mask64", "block", "observed", "equal_group"},
}
# Bodies that only the AArch64 build compiles.
AARCH64 = {
    "mem": {"unlikely"},
    "compare": {"absent_in_block", "absent16", "group_absent"},
    "verified_copy": {"text16", "put16"},
    "verified_find": {"starts16"},
    "verified_scan": {"quiet_in_block", "quiet16", "equal16", "group_lacks"},
    "wide": {"words_in_block", "words4", "move4"},
}


def scan():
    for path in sorted((ROOT / "crates").glob("velc-*/src/*.rs")):
        if path.parent.parent.name not in {"velc-ffi", "velc-string", "velc-mem", "velc-ctype", "velc-sort", "velc-integer", "velc-path", "velc-math", "velc-fnmatch"}:
            continue
        code = path.read_text()
        # Match code, not descriptive comments.
        no_line_comments = re.sub(r"//[^\n]*", "", code)
        if re.search(r"\b(?:admit|assume|assume_specification|axiom)\s*[(<\[]", no_line_comments):
            raise SystemExit(f"unexpected axiom or assumption in {path}")
        trusted = re.findall(r"""(#\[cfg\(target_arch\s*=\s*"aarch64"\)\]\s*)?#\[verifier::external_body\]\s*(?:#\[[^\]]+\]\s*)*"""
                             r"(?:pub(?:\([^)]*\))?\s+)?(?:unsafe\s+)?fn\s+(\w+)", code)
        stem = path.parent.parent.name.removeprefix("velc-") if path.stem == "lib" else path.stem
        expected = {("", name) for name in TRUST.get(stem, ())} | {("aarch64", name) for name in AARCH64.get(stem, ())}
        found = {("aarch64" if only else "", name) for only, name in trusted}
        if found != expected or len(trusted) != code.count("verifier::external_body"):
            raise SystemExit(f"review trusted operations in {path}: {sorted(found ^ expected)}")


scan()
if sys.argv[1:] == ["--trust"]:
    raise SystemExit
data = json.loads(Path(sys.argv[1]).read_text())
summary = data["verification-results"]
if not (summary["success"] and summary["is-verifying-entire-crate"] and
        not summary["encountered-error"] and not summary["encountered-vir-error"] and
        summary["verified"] >= 374 and summary["errors"] == 0):
    raise SystemExit(f"verification incomplete: {summary}")
if data["verus"]["commit"] != "c2ee7483d80a0141c54b29955b53c1b4f8774bf6":
    raise SystemExit(f"unreviewed verifier version: {data['verus']}")
required = ("transfer::move_bytes", "transfer::forward", "transfer::backward",
            "transfer::window", "fill::set_bytes", "compare::compare_bytes", "compare::difference", "compare::scan64", "compare::decoded",
            "compare::first_byte", "compare::last_byte", "raw::sse_mask", "raw::avx_mask")
missing = ["velc::memory::" + name for name in required
           if "velc::memory::" + name not in data["func-details"]]
missing.extend("velc::strings::verified_scan::"+name for name in ("length","compare","find_first","find_last","scan_set","compare_versions")
               if "velc::strings::verified_scan::"+name not in data["func-details"])
missing.extend("velc::strings::verified_copy::"+name for name in ("copy","copy_fit","cat_fit","cat_bound","place_known","mark_token")
               if "velc::strings::verified_copy::"+name not in data["func-details"])
missing.extend("velc::memory::"+name for name in ("memcpy","memmove","memset","memcmp")
               if "velc::memory::"+name not in data["func-details"])
missing.extend("velc::memory::extra::"+name for name in
               ("memchr","memrchr","memccpy","mempcpy","bcmp","bcopy","bzero","explicit_bzero")
               if "velc::memory::extra::"+name not in data["func-details"])
for mod, funcs in {
    "errors": "text_index render",
    "verified_find": "critical choose_pivot plan_step right_skip left_skip remember grow right left matches find",
    "verified_scan": "materialize pointer_first pointer_last pointer_set",
    "verified_copy": "copy_return token_pointers token_slot",
}.items():
    for func in funcs.split():
        full=f"velc::strings::{mod}::{func}"
        if full not in data["func-details"]:
            missing.append(full)
for module, items in {
    "ctype": "isalnum isalpha isascii isblank iscntrl isdigit isgraph islower isprint ispunct isspace isupper isxdigit tolower toupper toascii __isalnum_l __isalpha_l __isblank_l __iscntrl_l __isdigit_l __isgraph_l __islower_l __isprint_l __ispunct_l __isspace_l __isupper_l __isxdigit_l __tolower_l __toupper_l",
    "path": "basename dirname base_nonempty dir_nonempty",
    "strings::wide": "width length order cmp search find copying window first_substring suffix_until_nul first_short substring wcslen wcsnlen wcscmp wcsncmp wcschr wcsrchr wcscpy wcsncpy wcpcpy wcpncpy wcsstr wcswcs key_plan transform",
    "strings::wide::wide_ops": "c_extent append_at concatenate has span span_entry pbrk plan materialize apply_token token_entry token",
    "strings::wide::column_width": "classify narrowing span wcwidth wcswidth",
    "ctype::table": "mask case_slot masks cases bias",
    "math::fenv": "read_flags add_flags clear_flags mode replace_mode",
    "math::adjacent80": "nan80 step80 rank_after80 plan80",
    "math::toward": "y_nan toward64 toward32 x_nan64 x_nan32",
    "math::logbase": "route64 route32 close2 reduce64 reduce32 reduce_ten64 reduce_ten32",
    "math::inverse": "inv_route inv_head",
    "math::cbrt": "magnitude64 magnitude32 route64 route32 seed64 seed32 upward_grid",
    "math::near": "log_path log_reduce64 log_reduce32 exp_path64 exp_path32 scale64 scale32",
    "math::selection": "choose64 choose32",
    "math::inverse32": "angle_bits asin_route acos_route truncate_root",
    "math::hypot": "order64 order32 route64 route32 factor64 factor32",
    "math::decomp": "step64 step32 normalize64 normalize32 split_exp64 split_exp32 split_frac64 split_frac32 frexp_value modf_tails modf_middle scaled_remainder low_remainder exact_shift64 logb_top64 logb_top32 logb_bits64 logb_bits32",
    "math::rounding": "rounding_mode already_inexact clear_new_precision up nearest_cell round_bits64 round_bits32",
    "fnmatch": "fold matches inside next leading_ok find_closing matched retry_star",
    "math": "abs64 sign_copy64 sign64 finite64 classify64 abs32 sign_copy32 sign32 finite32 classify32",
    "path::scans": "width reverse",
    "sort": "bounds window record_at search_pointer windows left sift traced_compare credit_spend credit_total bottom_up heap_depth_word_cap up_heap_band insert limited_insert repair ascending_sample extract reorder find monotone reverse exchange exchange_bytes",
    "integer": "magnitude from_magnitude signed_image division swap_pairs rank_at first abs labs llabs imaxabs div ldiv lldiv imaxdiv ffs ffsl ffsll swab",
}.items():
    missing.extend(f"velc::{module}::{item}" for item in items.split()
                   if f"velc::{module}::{item}" not in data["func-details"])
missing.extend("velc::"+fullname for fullname in (
    "memory::extra::byte_position","memory::extra::copy_through", "memory::extra::transfer_prefix", "strings::verified_scan::byte_position", "strings::verified_find::match_charge",
    "strings::wide::ptr", "strings::wide::wide_ops::pointer", "path::scans::offset","path::scans::clear_tail")
    if "velc::"+fullname not in data["func-details"])
if missing:
    raise SystemExit(f"missing verifier items: {missing}")
print(f"Verus {data['verus']['version']} verified={summary['verified']} errors=0; "
      f"checked core present, {sum(map(len, TRUST.values()))} explicit trusted operations")

