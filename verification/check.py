#!/usr/bin/env python3
"""Fail closed on a verifier error, partial run, changed trust list or missing core.

usage: check.py VERIFICATION.json | --aarch64 < VERIFICATION.json | --trust (trust list only)
"""
import json
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[1]
# A review tripwire, not a proof that unannotated code is verified. In
# particular the raw instruction wrappers (except the proved mask composers) and C adapters are outside the verus! regions.
TRUST = {
    "length": {"block_rewind"},
    "lanes_x86_64": {"borrowed_key_mask"},
    "key_read": {"Memory"},
    "block_aarch64": {"stop_mask", "quiet_mask", "zero_words"},
    "block_x86_64": {"stop_mask"},
    "mem": {"sample"},
    "sort": {"Answers", "bridge_address", "call_plain", "raw_search_compare", "raw_compare", "swap_bytes"},
    "fnmatch": set(),
    "representation": {"encode_transport32", "decode_binary32", "encode_transport64", "decode_binary64"},
    "decomp_sse": {"fp_effect32", "fp_effect64"},
    "rounding": {"mx_round32", "mx_round64"},
    "path": {"literal_ptr"},
    "verified_copy": {"put_at", "pad_at"},
    "transfer": {"pair", "disjoint_rep", "fixed"},
    "fill": {"pair", "fill_rep"},
    "compare": {"odd2", "odd4", "odd8", "observed", "equal_group", "search_block"},
}
# Bodies that only the AArch64 build compiles.
AARCH64 = {
    "mem": {"unlikely"},
    "compare": {"odd16", "read_mask64", "arm_key_mask"},
    "verified_copy": {"put_windows"},
    "verified_find": {"both_key_mask"},
    "wide": {"move4"},
}
# The same for x86-64.
X86_64 = {
    "mem": {"identify", "saved_state", "remembered", "remember"},
    "compare": {"odd16", "zmm_mask", "ymm_masks"},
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
        trusted = re.findall(r"""(?:#\[cfg\((?:all\()?target_arch\s*=\s*"(\w+)"[^\]]*\)\]\s*)?#\[verifier::external_body\]\s*(?:#\[[^\]]+\]\s*)*"""
                             r"(?:pub(?:\([^)]*\))?\s+)?(?:unsafe\s+)?(?:fn|tracked struct)\s+(\w+)", code)
        stem = path.parent.parent.name.removeprefix("velc-") if path.stem == "lib" else path.stem
        expected = {("", name) for name in TRUST.get(stem, ())} | {("aarch64", name) for name in AARCH64.get(stem, ())} \
            | {("x86_64", name) for name in X86_64.get(stem, ())}
        found = set(trusted)
        if found != expected or len(trusted) != code.count("verifier::external_body"):
            raise SystemExit(f"review trusted operations in {path}: {sorted(found ^ expected)}")


scan()
if sys.argv[1:] == ["--trust"]:
    raise SystemExit
arm = sys.argv[1:] == ["--aarch64"]
data = json.load(sys.stdin) if arm else json.loads(Path(sys.argv[1]).read_text())
summary = data["verification-results"]
if not (summary["success"] and summary["is-verifying-entire-crate"] and
        not summary["encountered-error"] and not summary["encountered-vir-error"] and
        summary["verified"] >= 374 and summary["errors"] == 0):
    raise SystemExit(f"verification incomplete: {summary}")
if data["verus"]["commit"] != "fb5279106582f89d3b3124a4650f55c31780443c":
    raise SystemExit(f"unreviewed verifier version: {data['verus']}")
required = ("transfer::move_bytes", "transfer::forward", "transfer::backward",
            "transfer::window", "fill::set_bytes", "compare::compare_bytes", "compare::difference", "compare::scan64", "compare::decoded",
            "compare::block", "compare::first_byte", "compare::last_byte")
# On Arm read_mask64 is a trusted load, not a verified mask composer.
required += ("compare::compare_ends", "compare::compare_short") if arm else ("compare::read_mask64",)
missing = ["velc::memory::" + name for name in required
           if "velc::memory::" + name not in data["func-details"]]
missing.extend("velc::strings::verified_scan::"+name for name in ("length","compare","find_first","find_last","scan_set","compare_versions")
               if "velc::strings::verified_scan::"+name not in data["func-details"])
missing.extend("velc::strings::verified_copy::"+name for name in ("copy","copy_fit","quiet_end","cat_fit","cat_bound","place_known","mark_token")
               if "velc::strings::verified_copy::"+name not in data["func-details"])
missing.extend("velc::memory::"+name for name in ("platform","moving","setting","comparing")
               if "velc::memory::"+name not in data["func-details"])
missing.extend("velc::memory::extra::"+name for name in
               ("searching",)
               if "velc::memory::extra::"+name not in data["func-details"])
for mod, funcs in {
    "errors": "text_index render",
    "verified_find": "critical fold_critical agree far_step choose_pivot plan_step right_skip left_skip remember grow right left first_start short_length short_string long_string matches find",
    "verified_scan": "materialize pointer_first pointer_last pointer_set scan_reject",
    "verified_copy": "copy_return token_pointers token_slot",
}.items():
    for func in funcs.split():
        full=f"velc::strings::{mod}::{func}"
        if full not in data["func-details"]:
            missing.append(full)
decomp_x86 = "frexp frexpf nextafter nextafterf logb logbf "
x86_items = {
    "math::adjacent80": "nan80 step80 rank_after80 plan80",
    "math::toward": "y_nan toward64 toward32 x_nan64 x_nan32",
    "math::selection": "choose64 choose32 bits64 bits32",
    "math::rounding": "rounding_mode already_inexact clear_new_precision up nearest_cell round_bits64 round_bits32 lrint lrintf llrint llrintf",
}
for module, items in {
    **({"math::rounding": "lrint lrintf llrint llrintf lround lroundf llround llroundf",
        "math::selection": "fmax fmaxf fmin fminf"} if arm else x86_items),
    "extent": "element load load_at store copy_prefix Extent::split_off Extent::join Extent::place_of Extent::read",
    "strings": "strlen strnlen strcmp strncmp find strchr strchrnul strrchr strcpy stpcpy strncpy stpncpy strcat strncat strspn strcspn strpbrk",
    "strings::verified_copy": "copy_string copy_return put put_zeros" + ("" if arm else " copy_block"),
    "strings::compatibility": "index rindex strcoll strcoll_l strxfrm strxfrm_l",
    "strings::extended": "memmem strcasestr strstr strsep strtok_r strlcat strlcpy",
    "memory::extra": "memchr memrchr",
    "strings::length": "observe length probe within skip_quiet quiet16 quiet_in_block quiet_marks quiet_marked block_in_page",
    "lanes": "first_byte first_byte_from",
    "memory::compare": "skip_absent absent16 absent_in_block absent_marks",
    "strings::verified_scan": "stop_marks skip_equal equal16 equal_marked",
    "ctype": "isalnum isalpha isascii isblank iscntrl isdigit isgraph islower isprint ispunct isspace isupper isxdigit tolower toupper toascii __isalnum_l __isalpha_l __isblank_l __iscntrl_l __isdigit_l __isgraph_l __islower_l __isprint_l __ispunct_l __isspace_l __isupper_l __isxdigit_l __tolower_l __toupper_l",
    "path": "basename dirname basename_of dirname_of base_nonempty dir_nonempty",
    "strings::wide": "wcslen wcscmp wcsncmp wcschr wcsrchr wcsnlen wcscoll wcscoll_l wcsxfrm wcsxfrm_l read_key forward width length order cmp search search_last copying window counted_window debit resume_words suffix_until_nul first_short first_tail first_tail_budget substring compare find copying_end key_plan transform collate",
    "strings::verified_find::wide_two_way": "critical_words word_pivot word_plan word_right word_left find_words",
    "strings::wide::wide_ops": "c_extent append_at concatenate has span span_entry pbrk plan materialize apply_token token",
    "strings::wide::column_width": "classify narrowing span wcwidth columns wcswidth",
    "ctype::table": "mask case_slot masks cases bias",
    "math": "fabs copysign __signbit finite __fpclassify fabsf copysignf __signbitf finitef __fpclassifyf",
    "math::logbase": "route64 route32 close2 reduce64 reduce32 reduce_ten64 reduce_ten32",
    "math::inverse": "inv_route inv_head",
    "math::cbrt": "magnitude64 magnitude32 route64 route32 seed64 seed32 upward_grid",
    "math::near": "log_path log_reduce64 log_reduce32 exp_path64 exp_path32 scale64 scale32",
    "math::inverse32": "angle_bits asin_route acos_route truncate_root",
    "math::hypot": "order64 order32 route64 route32 factor64 factor32",
    "math::decomp": ("" if arm else decomp_x86) + "modf modff step64 step32 normalize64 normalize32 split_exp64 split_exp32 split_frac64 split_frac32 frexp_value modf_tails modf_middle scaled_remainder low_remainder exact_shift64 logb_top64 logb_top32 logb_bits64 logb_bits32",
    "fnmatch": "fold matches inside next leading_ok find_closing matched retry_star",
    "math::bits": "abs64 sign_copy64 sign64 finite64 classify64 abs32 sign_copy32 sign32 finite32 classify32",
    "path::scans": "given read width reverse fill_byte",
    "sort": "bounds window record_at search_pointer windows left sift traced_compare credit_spend credit_total bottom_up heap_depth_word_cap up_heap_band insert limited_insert repair ascending_sample extract reorder sort_cells sort_array search_array rows compare find monotone reverse exchange exchange_bytes bsearch qsort __qsort_r compare_bridge",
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
      f"checked core present, {sum(map(len, TRUST.values()))} common explicit trusted operations")

