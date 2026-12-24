#!/usr/bin/env python3
"""Record a locally completed check without equating symbol presence with compatibility."""
from datetime import datetime, timezone
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "verification"))
from components import PROFILE
import mutation_receipts


def run(*args):
    return subprocess.check_output(args, text=True).strip()


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def save(path, data):
    path.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n")


def require(ok, what):
    if not ok:
        raise SystemExit(f"missing or inconsistent evidence: {what}")



# These records also bind the streamed outputs to the exact canonical
# reference bytes, not just both programs making the same mistake.
STATIC_STREAMS = {
    "mb": (0, 334425240, "a3bbcd19a614a0367a324200fa983437e1bc4356e6b8aa55fc4bfc15d0fa7bdf", "11f3960000000000"),
    "strftime": (40, 303849000, "a2a4d109bfb764d988c8321e65a380996149403f6be64f44392017c93735555c", "303030303030009b"),
    "civil": (31, 149587849, "0e4a2e23df1a7ba35526742c8e68907a2f46026eb76dd4778a728983a627deca", "633438373138300a"),
    "timezone": (32, 75715680, "7fa5ba385637711228f774bb4e4dde9361f9a0aa097b220f78bbf94cfef68706", "0000000000000000"),
}


def checked_static_streams(directory):
    outcomes = {}
    for module, (status, count, tagged, tail) in STATIC_STREAMS.items():
        actual = json.loads((directory / (module + ".status.json")).read_bytes())
        expected = {
            "module": module, "musl": status, "velc": status, "expected_exit": status,
            "stdout_bytes": count, "stdout_sha256": tagged, "stdout_tail_hex": tail,
            "stderr_bytes": 0,
        }
        require(actual == expected, f"actual bounded dual-input statuses/bytes: {module}")
        old = [line.split() for line in (directory / (module + ".txt")).read_text().splitlines()]
        require(old == [[tagged,"musl.stdout"],[tagged,"velc.stdout"],
                        [str(count),"musl.stdout"],[str(count),"velc.stdout"],[str(2*count),"total"]],
                f"earlier retained scratch receipt format: {module}")
        outcomes[module] = actual
    return outcomes

LINUX_PREV = 'source tools/env.sh; tests/diff/run.sh "$MUSL_SO" target/avx2/libvelc.so target/tests/diff-avx2'
LINUX_GATE = "bash tests/s92r-linux/negative.sh"
LINUX_NEXT = "bash tests/s92r-timex/negative.sh"
LINUX_PASS = "PASS Linux prctl syscall selector and both LP64 width mutations rejected without object"
LINUX_CASES = (
    ("prctl", 26, "[157usize, option as usize, a, b, c, d]", "[156, option as usize, a, b, c, d]"),
    ("arch_prctl", 33, "[158usize, option as usize, arg]", "[158, option as usize, (arg as u32) as usize]"),
    ("personality", 40, "[135usize, persona]", "[135, (persona as u32) as usize]"),
)
LINUX_SUMMARY = "verification results:: 48 verified, 1 errors"
LINUX_POST = "error: postcondition not satisfied"
LINUX_ABORT = "error: aborting due to 1 previous error"


def linux_negative_log_view(log):
    """Return None on ambiguous/incorrect Linux gate transcript; never edit log."""
    if LINUX_GATE not in log.splitlines():
        return log
    rows = log.splitlines(keepends=True)
    def one(line):
        ids = [i for i, row in enumerate(rows) if row == line + "\n"]
        if len(ids) != 1:
            raise ValueError("missing or duplicate Linux gate boundary")
        return ids[0]

    try:
        prev, gate, next_, passed = map(one, (LINUX_PREV, LINUX_GATE, LINUX_NEXT, LINUX_PASS))
        starts = [one(f"mutation={tag} exit=1 object=absent") for tag, _, _, _ in LINUX_CASES]
        if not (prev < gate and gate+1 == starts[0] < starts[1] < starts[2] < passed == next_-1):
            return None
        if [x.strip() for x in rows[gate+1:next_] if x.startswith("mutation=")] != [
                f"mutation={tag} exit=1 object=absent" for tag, _, _, _ in LINUX_CASES]:
            return None
        remove = set()
        directories = set()
        for (tag, line, spec, mutant), low, high in zip(LINUX_CASES, starts, starts[1:] + [passed]):
            region = rows[low+1:high]
            errors = [(i, x) for i,x in enumerate(region) if re.match(r"(?i)^error(?:\[[^]]+\])?:", x)]
            if len(errors)!=2 or [x for _,x in errors] != [LINUX_POST+"\n",LINUX_ABORT+"\n"]:
                return None
            (p,_),(f,_) = errors
            where = re.fullmatch(r" +--> (/[^\n]+/tmp\.[A-Za-z0-9]+)/" + tag +
                                 rf"/checks\.rs:{line}:13\n", region[p+1])
            if (not where or f<=p+6 or
                    region[p+3] != f"{line} |     ensures r == {spec}\n" or
                    not region[p+4].endswith(" failed this postcondition\n") or
                    region[p+6] != f"{line+2} |     {mutant}\n" or
                    region.count(LINUX_SUMMARY+"\n")!=1 or region[f-1]!=LINUX_SUMMARY+"\n" or
                    any(x.strip() for x in region[f+1:])):
                return None
            directories.add(where[1])
            remove.update((low+1+p,low+1+f))
        if len(directories)!=1 or len(remove)!=6:
            return None
    except (ValueError, IndexError):
        return None
    return "".join(row for i,row in enumerate(rows) if i not in remove)


def record():
    out = Path("evidence")
    out.mkdir(exist_ok=True)
    targets = Path("target")
    log = Path(sys.argv[1]).read_text()
    owner_plan = mutation_receipts.plan(Path("verification/mutation-owners.tsv"))
    owners = json.loads((targets/"tests/global-mutation-owners.json").read_bytes())
    mutation_receipts.validate_records(Path.cwd(), owner_plan, owners["cases"])
    require(f"PASS global mutation owner receipts: {len(owner_plan)} exact compiler entry/input pairs" in log
            and "PASS mutation receipt controls:" in log, "actual global verifier proof rejections and routes")
    save(out/"global-mutation-owners.json",owners)
    require("PASS stat normalization rejects cleared semantic inode" in log and
            "Float mantissa cut: 17280 finite hex" in log, "record and float-cut checked data flow")
    # Reject actual compiler diagnostics, including Rust E-codes. A supported
    # function name such as "perror:" is not the token "error:".
    diagnostic = re.compile(r"(?im)(?<![A-Za-z0-9_])(?:fatal\s+)?error(?:\[[A-Z0-9_-]+\])?:")
    require(diagnostic.search("PASS perror: 220 paired") is None and
            all(diagnostic.search(x) for x in ("file.c:8:7: error: bad", "error[E0308]: bad", "FATAL ERROR: bad")),
            "compiler diagnostic controls")
    # This checked VM-lock negative writes its genuine uncompiled verifier
    # diagnostic to make's stdout. Honor only that exact line, enclosed by
    # this exact pair of recipe markers, once. Retain the original raw log
    # for every other assertion and do not waive any other error.
    expected = re.compile(
        r"(?m)(?<=^bash tests/vmlock-all/negative\.sh\n)"
        r"^error: postcondition not satisfied\n"
        r"(?=^bash tests/remap-file-pages/check\.sh target/velc$)")
    def diagnostic_failure(candidate):
        view = linux_negative_log_view(candidate)
        if view is None:
            return True
        sanitized, ignored = expected.subn("", view)
        return ignored > 1 or diagnostic.search(sanitized) is not None
    expected_example = ("bash tests/vmlock-all/negative.sh\n"
                        "error: postcondition not satisfied\n"
                        "bash tests/remap-file-pages/check.sh target/velc\n")
    require(not diagnostic_failure(expected_example)
            and all(diagnostic_failure(item) for item in (
                "error: postcondition not satisfied\n",
                expected_example.replace("/remap-file-pages/", "/wrong/"),
                expected_example.replace("postcondition not satisfied", "cannot find module"),
                expected_example + "error[E0308]: unrelated diagnostic\n",
                expected_example + expected_example,
                "error: postcondition not satisfied\n" + expected_example)),
            "tight intentional VM-lock diagnostic scope")
    # Compiler-free synthetic check of the precise Linux transcript grammar.
    synthetic = [LINUX_PREV, LINUX_GATE]
    for tag, line, spec, mutant in LINUX_CASES:
        synthetic += [f"mutation={tag} exit=1 object=absent", LINUX_POST,
                      f"  --> /synthetic/tmp.fixtureOnly/{tag}/checks.rs:{line}:13",
                      "   |", f"{line} |     ensures r == {spec}",
                      "   |  ^ failed this postcondition", f"{line+1} | {{",
                      f"{line+2} |     {mutant}", LINUX_SUMMARY, LINUX_ABORT, ""]
    synthetic += [LINUX_PASS, LINUX_NEXT]
    example = "\n".join(synthetic) + "\n"
    expected_view = "".join(x for x in example.splitlines(keepends=True)
                            if x not in {LINUX_POST+"\n", LINUX_ABORT+"\n"})
    require(example.count(LINUX_POST+"\n") == example.count(LINUX_ABORT+"\n") == 3
            and linux_negative_log_view(example) == expected_view
            and not diagnostic_failure(example)
            and not diagnostic_failure(example + expected_example)
            and all(diagnostic_failure(x) for x in (
                example+example,
                example.replace(LINUX_PREV+"\n", "", 1),
                example.replace(LINUX_NEXT, "wrong-next-recipe", 1),
                example.replace("mutation=prctl exit=1 object=absent\n", "", 1),
                example.replace("exit=1", "exit=0", 1),
                example.replace("object=absent", "object=present", 1),
                example.replace("checks.rs:26:13", "checks.rs:27:13", 1),
                example.replace("checks.rs:26:13", "elsewhere.rs:26:13", 1),
                example.replace(LINUX_SUMMARY, LINUX_SUMMARY+"\n"+LINUX_SUMMARY, 1),
                example.replace(LINUX_POST+"\n", "", 1)+LINUX_POST+"\n",
                example.replace(LINUX_POST, LINUX_POST+"\n"+LINUX_POST, 1),
                "synthetic.c:4: error: synthetic GCC diagnostic\n"+example,
                example+"error[E0308]: synthetic Rust diagnostic\n",
                example.replace(LINUX_SUMMARY, "synthetic.c:4: error: synthetic GCC diagnostic\n"+LINUX_SUMMARY, 1),
                example.replace(LINUX_SUMMARY, "error[E0308]: synthetic Rust diagnostic\n"+LINUX_SUMMARY, 1),
            )), "tight intentional Linux diagnostic scope")
    require(not diagnostic_failure(log), "compiler error")
    summary = re.search(r"(\d+) tests run: (\d+) passed, 0 skipped", log)
    require(summary and summary.group(1) == summary.group(2), "nextest summary")
    require(log.count("missing-archive control") == 6, "freestanding C and C++")
    require(log.count("PASS static PIE: native TLS") == 3, "static PIE per ISA profile")
    require(log.count("PASS own interpreter: 6 byte-identical PIE inputs") == 3,
            "owned interpreter per CPU profile")
    require(log.count("PASS executable IE TLS: unchanged upstream static/owned dynamic") == 3, "ordinary main initial-exec TLS and bounded plugin refusal in each release profile")
    require("PASS executable IE TLS displacement mutation rejected before object emission" in log, "main TLS displacement proof sensitivity")
    require(log.count("PASS native sibling dependency: same ELF/providers") == 3,
            "exact sibling dependency and rollback per CPU profile")
    require(log.count("PASS local linear dependencies: 36 paired") == 3 and "PASS linear publication index intentional proof failure" in log, "bounded live dependency graph and rejected index mutation")
    require("PASS dependency basename intentional proof failure, no emitted object" in log,
            "basename proof rejection")
    for witness in ("PASS renameat2: owned directory/inode swaps", "PASS renameat2 actual route and destination-address mutations rejected",
                    "Decimal compatibility: 34466 defined pinned records exact", "Decimal compatibility proofs reject incorrect zero suffix",
                    "PASS synthetic psignal and psiginfo labels", "private self posting/checkpoint: first/duplicate, disabled/masked retention, join sentinel, LIFO and TSD",
                    "Verus rejected cooperative checkpoint mutation"):
        require(witness in log, "source-bound tested S35 witness: " + witness)
    require("PASS synthetic runner sequencing: two fresh invocations" in log and "Memory-only record parsing: 17350" in log, "release reporter controls and wire record tests")
    require("Floyd proof refuses object with wrong largest child" in log and "Civil exact admission proof rejects" in log and "PASS native h_errno object/copy" in log, "heap, civil-time and isolated host diagnostics")
    require("PASS printable long: 101696 exact rows" in log and "PASS printable long: strict numeral kernel" in log,"printable numeral native and formal checks")
    require("PASS scandir native fixture:" in log, "real directory ownership and cleanup checks")
    for family in ("logbase", "mremap", "stdio_perror", "loader_relro", "atfork", "glob", "scandir", "namedsem", "legacyip", "ipc", "random", "avl", "search_probe", "pow_mask", "fsstat", "termios", "rng", "procfd", "strftime", "accounts", "sqrt", "trig32", "float32", "trig", "exp", "fmod", "event", "stdio_popen", "stdio_memstream", "stdio_wprintf", "stdio_wprintf_ptr", "stdio_fwide", "stdio_wide_decimal", "stdio_wide80", "stdio_wide_positional", "stdio_wide_scan", "stdio_wide_source", "stdio_ungetwc", "scan", "scan_float_file", "accounts_align", "accounts_colon", "regex", "tmpfile", "wmem", "wctype", "atan", "atan32", "inverse32", "tanf", "pow", "log", "scale", "netdb", "ilogb", "toward", "adjacent80", "hypot", "cbrt", "near", "hyper", "invhyper", "remquo", "lua_tan", "lua_inverse", "stdio_default_extent", "stdio_default_readv", "selection", "powf", "stdio_fast_waiter", "stdio_fast_cursor", "x87round", "decomp80", "complex", "round80", "erf", "log80", "exp80", "scale_total", "hypot80", "sincos", "exp2", "csqrt", "decomp_values"):
        require(f"PASS {family} intentional proof failure, no emitted object" in log,
                f"{family} executable proof control")
    require(log.count("PASS event descriptors: private epoll") == 2, "real event descriptors")
    require(log.count("PASS accounts: synthetic") == log.count("PASS sqrt: 161600 exact") == 2, "account fixtures and pointwise sqrt comparison")
    require(log.count("PASS scaling: 51872 exact") == 2 and log.count("PASS native atan oracle:") == 2, "binary80 scaling and unmodified atan drivers")
    require(log.count("PASS atan: 84528 exact") == 2, "atan/atan2 native interpreter ownership")
    require("1714788 records 0 differing" in log and "native pinned upstream wcstol" in log,"owned wide integer native parity")
    require("PASS tan80 native: 540000 raw rows in each of four native runs" in log
            and "PASS tan80 wrong compensated-cotangent selector rejected before object" in log
            and "tan80 op 0: 611 high-precision outputs, 522 exact, max encoding distance 1" in log, "native binary80 tangent and compensated reciprocal")
    require(all(f"PASS real sort {which} address mutation rejected" in log
                for which in ("overlap", "callback", "returned")),
            "actual checked sort address paths")
    require("PASS Floyd extraction callback budget rejects a repeated sibling callback" in log
            and "PASS Floyd same-object native record, guard and key regression" in log,
            "source-linked Floyd extraction callback ceiling")
    require("PASS heap builder linear callback budget rejects a repeated parent callback" in log,
            "source-linked linear heap building callback ceiling")
    require("PASS bounded total qsort callbacks over 640 guarded native applications" in log
            and "PASS repeated terminal insertion callback exceeds the live comparison budget" in log,
            "composed actual adaptive and heap callback ceiling")
    require("PASS open and openat mode/flag plan: twelve actual syscall entry observations" in log
            and "PASS live openat mode-dispatch mutation rejected" in log
            and "PASS live shadow nondigit-prefix mutation rejected" in log
            and "PASS live syncfs-only syscall selector mutation rejected" in log,
            "native open marshaling, caller stream decimal and filesystem selector witnesses")
    require("Eight near-minimum conversions under separate read-only input guards" in log,
            "bounded binary80 minimum-normal transition witness")
    require("Eight deeper-subnormal conversions under separate read-only input guards" in log
            and "PASS rejects wrong address and member without changing actual ELF" in log
            and "In-memory network-order integers: 196,608 exact checked records" in log,
            "binary80 deeper subnormal and exact linked resolver integer ownership witnesses")
    require(log.count("3200 x87 deeper-subnormal rows exact; 7552 excluded") == 4,
            "all 25 additional signed-division exponent strata at midpoint and independent edges")
    require("PASS wide divisor binary80: 1536 pinned exact; 3168 excluded from the pinned parity claim" in log
            and "PASS wide binary80 scope and true divisor mutations rejected before object" in log,
            "32 further native x87 divide bands with exact input, range refusal and active proof")
    require("PASS native gamma: 480000 raw observations each on static and same-PIE runtimes" in log
            and "PASS independent moderate finite gamma oracle" in log
            and "PASS gamma native threshold and factorial-bound mutations rejected before object" in log,
            "pinned native Gamma values and checked classification with separately sampled ideal results")
    require("PASS zero/one-bit binary80: 1152 pinned exact (768 original, 384 newly admitted); 3840 excluded from the pinned parity claim" in log
            and "PASS zero/one-bit binary80 scope and exact extended divisor mutations rejected before object" in log
            and "Sixteen binary80 floor conversions" in log,
            "real x87 zero/one-bit quotient staging and exact signed divisor images")
    require(log.count("1280 x87 workspace-overflow rows exact; 9472 excluded") == 2,
            "admitted workspace-derived binary80 saturation and explicit exclusions")
    require("PASS early binary80 underflow: 1280 pinned exact; 8704 excluded from the pinned parity claim" in log
            and "PASS early binary80 underflow scope and min-normal operand mutations rejected before object" in log,
            "ambient reduced-PC early decimal underflow and preserved excluded classes")
    require(log.count("1536 x87 early-overflow rows exact; 3840 excluded") == 2,
            "admitted early binary80 saturation and explicit excluded rows")
    require(log.count("PASS Two-Way searches: 14400 valid guarded results") == 3
            and "PASS Two-Way comparison budget rejects a double charged critical iteration" in log,
            "actual Two-Way comparison budget and native search oracle")
    require("PASS isastream: incorrect zero-status classifier rejected" in log
            and "PASS pthread-reference-disposition: incorrect positive EAGAIN selection rejected" in log,
            "source-bound isastream and pthread disposition negative controls")
    require(log.count("PASS memccpy: 11250 guarded calls") == 3
            and "PASS memccpy one-byte-short prefix mutation" in log, "same-image memccpy transfer and frame")
    require(all(f"x87 PC={bits}: 160/160 pinned records agree" in log for bits in (24, 53, 64))
            and "57600 reduced/full-PC binary80 held-out" in log, "compact binary80 reduced/full PC scopes")
    require(log.count("6400 exact normal or PC64 comparisons; 2816 excluded reduced-PC rows") == 2
            and "Four normal reduced-PC conversions on a protected 16 KiB pthread stack" in log,
            "bounded legacy binary80 reduced-PC scope and exclusions")
    require("PASS reference utmp(x): 16 ABI-only dispositions" in log, "reference-only utmp/utmpx ABI")
    require("PASS trig80 immediate x87 C1 status before scalar result stores: 792000 rows each" in log
            and "PASS trig80 cleanup-after-rounding native negative:" in log, "register-retained binary80 kernel C1 behavior")
    require("PASS trig80 native: 792000 raw rows in each of four native runs" in log
            and "PASS trig80 shifted table-index mutation rejected before object" in log
            and "PASS trig80 corrupted source table rejected by independent Machin certificate" in log
            and "trig80 op 1: 300 high-precision outputs, 245 exact, max encoding distance 1" in log, "native binary80 full-range trig and independent guarded reduction")
    require("PASS trig binary64 workspace certificate:" in log and "PASS corrupt binary64 table rejected" in log,"actual wide-angle reducer certificate")
    require(log.count("PASS local netdb:") >= 1, "local-only netdb static fixture")
    require(log.count("PASS numeric netdb: owned interpreter") == 2, "numeric netdb offline ownership")
    require(log.count("PASS fmod: 240000 exact") == 2, "pointwise fmod comparison")
    require(log.count("PASS exp: 257504 exact") == 2, "pointwise exp comparison")
    require(log.count("PASS trig: 2445568 exact") == 2, "pointwise trig comparison")
    require(log.count("PASS float32: 2432896 exact") == 2, "pointwise float32 comparison")
    require(log.count("PASS trig32: 2432896 exact") == 2, "pointwise trig32 comparison")
    require("PASS trig binary32 workspace certificate:" in log, "exhaustive dyadic reducer budget")
    require(log.count("PASS process/fd:") == 2, "process/fd syscall and vfork fixture")
    require("PASS dl intentional proof failure, no emitted object" in log,"dlerror clearing proof control")
    require("PASS native mremap: nine mapped-content/error cases" in log, "mremap native mapping ownership")
    require("PASS native SQLite 3.50.4 default amalgamation" in log, "full-default SQLite source on exact native runtimes")
    require("PASS original SQLite CLI 3.50.4: six exact private invocations" in log, "stock four-way SQLite shell and private database outputs")
    require("PASS original bzip2 1.0.8: eight stock SDK objects" in log, "stock native four-linkage bzip2 app")
    require("PASS zlib 1.3.1: 17 unchanged" in log, "pinned independent native zlib application and DSO")
    require("PASS process-shared mutex/condition: 8 mixed-owner executions" in log and
            "Shared futex-key misrouting and wrong final-waiter wake decisions both rejected" in log,
            "cross-runtime ordinary process-shared locks/conditions and verifier mutations")
    require("PASS non-robust PI mutexes: eight mixed static/owned-PIE processes" in log and "PASS PI proof controls: incorrect futex-key" in log,"real kernel PI wait and ownership controls")
    require("PASS robust mutexes: eight mixed-owner process-death runs" in log and "PASS robust proof controls: ownership, node and detached cleanup" in log, "non-PI robust mutex process/thread recovery and live proof controls")
    require("Original BusyBox grep: 4 synthetic UTF-8 checks exact" in log,
            "original single-applet grep with real UTF-8 folding, range and classes")
    require("PASS ten legacy native stdio symbols, byte/word effects and exact ELF attributes" in log,"protected/weak/default native legacy FILE binding and byte/word results")
    for tag, extended in (("ordinary",False),("long-options",True)):
        raw=json.loads(Path("target/tests/busybox-nproc-"+tag+".json").read_text())
        require(raw["applets"]==["nproc"] and raw["rows"]==8 and raw["long_options"] is extended and raw["scope"]=="synthetic topology only: wrapped static","BusyBox nproc synthetic 115-profile membership and option mode")
        save(out/("busybox-nproc-"+tag+".json"),raw)
    require("PASS rem80 native: 720000 raw comparisons each on static and same-PIE native runtimes" in log
            and "PASS rem80 independent exact dyadic 15648 canonical finite records, exponent gap up to 32765" in log
            and "PASS rem80 wrong x87 quotient-bit mutation rejected" in log, "binary80 remainder, quotient and x87 behavior")
    require("PASS cbrtl native: 240000 raw comparisons each on static and same-PIE native runtimes" in log
            and "PASS cbrtl independent exact integer cubes: 11262 canonical nonzero finite outputs; exact 7148; max encoding distances [1, 2, 2, 1]" in log
            and "PASS cbrtl wrong cube exponent mutation rejected" in log, "mixed SSE2 and x87 binary80 cube root")
    require("PASS select80 native: 720000 raw comparisons each on static and same-PIE native runtimes" in log
            and "PASS select80 independent exact dyadic 5268 finite records" in log
            and "PASS select80 wrong finite sign selection mutation rejected" in log, "binary80 max/min and positive difference")
    require("PASS cexp native: 720000 raw comparisons each on static and same-PIE native runtimes" in log
            and "PASS cexp wrong exponent split mutation rejected" in log, "native complex exponential and scaled overflow routes")
    require("PASS atan80 native: 720000 raw comparisons each on static and same-PIE native runtimes" in log
            and "atan80 op 2: 281 high-precision components; exact 280; max encoding distance 1" in log, "native x87 angle operations and complex argument swap")
    require("PASS exp10 native: 720000 raw comparisons each on static and same-PIE native runtimes" in log
            and "PASS exp10 wrong table index mutation rejected" in log
            and "PASS exp10 weak aliases resolve to their exact native owner addresses" in log, "owned decimal exponential table and aliases")
    require("PASS scalb native: 720000 raw comparisons each on static and same-PIE native runtimes" in log
            and "PASS scalb wrong NaN route mutation rejected" in log
            and "PASS scalb exact dyadic finite integer exponents:" in log, "owned scalb range and fenv")
    require("PASS rint direct DAZ: 720000 raw comparisons each on static and same-PIE native runtimes" in log
            and "PASS rint DAZ control-bit mutation rejected" in log
            and "PASS rint independent exact dyadic finite and DAZ:" in log, "direct rint/rintf DAZ values and hardware state")
    require("PASS nearbyint direct DAZ: 720000 raw comparisons each on static and same-PIE native runtimes" in log
            and "PASS nearbyint independent exact dyadic finite and DAZ:" in log, "nearbyint/f preserves native masked precision state")
    require("PASS floor/ceil direct DAZ/FTZ: 720000 raw comparisons each on static and same-PIE native runtimes" in log
            and "PASS floor/ceil finite exact (non-DAZ special)" in log, "binary64 floor/ceil architecture-specific denormal status")
    require("PASS masked syslog and invalid priority; no transport permitted" in log
            and "mask priority facility varargs timestamp truncation reconnect stderr console fork" in log
            and "PASS out-of-frame syslog cursor rejected before object emission" in log
            and "actual output EAGAIN and invalid length modifier" in log
            and "PASS wrong errno conversion rejected before object emission" in log,
            "private syslog differential, unwrapped mask/no-I/O and sequential errno formatting")
    require("Function pointer identity agrees in two native static ELFs and the same PIE" in log
            and "Quotient iteration proof rejects omitted high-bit carry and skipped exact equality subtraction" in log,
            "native integer address partition and real finite-converter quotient step")
    require("PASS actual misplaced byte rejected before object emission" in log
            and "PASS byte-order actual storage: 65536 16-bit; 132098 32-bit; distinct call addresses" in log,
            "native integer reversal, stored byte lanes and distinct public ELF entries")
    require("PASS scalar ABI: 131300 inputs, distinct entries, signed division reconstruction and first-bit oracle" in log
            and "PASS integer leading-bit substitution rejected" in log and "PASS integer wrong signed remainder rejected" in log,
            "native scalar integer partition and checked intrinsic/refinement")
    require("wcsstr/wcswcs cases=116029" in log and "PASS wrong wide search" in log,
            "native wide substring location and verified pointer offset")
    require(log.count("PASS synthetic usershell (reference and native ET_EXEC/static PIE only), GNU/BSD SDK and dynamic ELF metadata\n") == 2
            and "PASS Verus rejects a shell line leaving no room" in log,
            "native owned-stream shell list iterator without ambient paths")
    require("Whole quotient proof rejects stopping before the least significant bit" in log,
            "conditional exact whole integer division in the live conversion loop")
    require("PASS significand native: 720000 raw comparisons each on static and same-PIE native runtimes" in log
            and "PASS significand wrong sentinel exponent mutation rejected" in log
            and "PASS significand finite exact normalization:" in log, "native normalization and exceptional signed exponent")
    require("PASS complex80 compatibility: 480000 two-component raw rows in each of four native runs" in log
            and "csqrtl finite 2^2000 + i0 yields +infinity + i0" in log
            and "cexpl finite 1000 - i0 yields +infinity - i0" in log, "pinned binary64-forwarding complex80 compatibility")
    require("PASS invhyper80 native: 720000 raw comparisons each on static and same-PIE native runtimes" in log
            and "PASS invhyper80 wrong binary80 exponent route mutation rejected" in log
            and "invhyper80 op 2: 2789 high-precision outputs, 1356 exact, max encoding distance 3" in log, "native x87 inverse hyperbolic and directed oracle")
    require("PASS hyper80 native: 720000 raw comparisons each on static and same-PIE native runtimes" in log
            and "PASS hyper80 wrong significand cutoff mutation rejected" in log
            and "hyper80 op 0: 8504 high-precision outputs, 790 exact, max encoding distance 21952" in log, "native x87 hyperbolic and directed oracle")
    require("PASS clogl native: 240000 two-component raw rows in each of four native runs" in log
            and "clogl extended range: finite real for 2^2000 - i0, signed negative-zero phase" in log
            and "clogl pinned finite-input norm can overflow" in log, "full-width extended complex logarithm")
    require("PASS cpow native: 720000 raw comparisons each on static and same-PIE native runtimes" in log
            and "PASS cpow wrong infinity recovery mutation rejected" in log, "native complex exponential and scaled overflow routes")
    require("PASS csinh native: 720000 raw comparisons each on static and same-PIE native runtimes" in log
            and "PASS csinh wrong rotation sign mutation rejected" in log
            and "PASS csinh/csinf overflow-window leaves the attenuated component finite" in log, "native complex sine with shared overflow scaling")
    require("PASS invtrig80 native: 480000 raw rows in each of four native runs" in log
            and "PASS invtrig80 native mutation: deleting endpoint FABS" in log
            and "invtrig80 op 1: 39340 high-precision outputs, 32127 exact, max encoding distance 2" in log, "native x87 inverse trigonometric and directed oracle")
    require("PASS ccosh native: 720000 raw comparisons each on static and same-PIE native runtimes" in log, "complex cosine and hyperbolic cosine")
    require("PASS erf80 native: 480000 raw rows in each of four native runs" in log, "binary80 error and complementary error functions")
    require("PASS complex80 compatibility: 960000 two-component raw rows in each of four native runs" in log
            and "complex80 trig compatibility: csinhl(1000+i0) overflows" in log, "ordered binary64 narrowing binary80 complex trig compatibility")
    require("PASS fma80 native: 480000 raw rows in each of four native runs" in log
            and "PASS fma80 wrong exponent spread rejected before object" in log
            and "fma80 usable finite nonzero oracle mode 2: 434 outputs, 11 mismatches, max encoding distance 1" in log, "native binary80 multiply-add and known pinned errors")
    require("PASS complex80 tangent compatibility: 480000 two-component raw rows in each of four native runs" in log
            and "complex80 tangent compatibility: ctanl and ctanhl lose the real 2^-1200 input" in log
            and "PASS complex80 tangent sign-rotation mutation loses the required negative zero" in log, "ordered complex80 tangent narrowing compatibility")
    require("PASS plain lgamma storage: co-addressed zeroed aliases, static, SDK GLOB_DAT and ordinary COPY, plain writes and reentrant isolation" in log, "plain log-gamma shared object and no loader expansion")
    require("PASS bessel0f native: 480000 raw rows in each of four native runs" in log
            and "PASS bessel0f wrong coefficient boundary rejected before object" in log
            and "bessel0f oracle y0f mode 3: 68 values, 58 differ, max abs 5.56e-6, away-from-zero steps 6" in log, "native binary32 order-zero Bessel and separate mathematical diagnostic")
    require("PASS bessel1 native: 480000 raw rows in each of four native runs" in log
            and "PASS bessel1 wrong sign bit rejected before object" in log
            and "bessel1 oracle y1 mode 1: 69 values, 64 differ, max abs 3.99, away-from-zero steps 12" in log, "native binary64 first-order Bessel with independent pole and root diagnostics")
    require("PASS besseln native: 480000 raw rows in each of four native runs" in log
            and "PASS besseln wrong extreme-order and phase mutations rejected before object" in log
            and "besseln oracle yn mode 3: 60 values, 60 differ, max abs 195.0, away-from-zero steps 9, near-zero steps 0, scaled max 1.34e-15" in log, "native binary64 variable-order Bessel and bounded runtime fixtures")
    require("PASS besselnf native: 480000 raw rows in each of four native runs" in log
            and "PASS besselnf wrong tiny bound and parity mutations rejected before object" in log
            and "besselnf oracle ynf mode 3: 68 values, 57 differ, max abs 1.01e+9, away-from-zero steps 157, near-zero steps 0, scaled max 9.15e-7" in log, "native binary32 variable-order Bessel and bounded runtime fixtures")
    require("PASS bessel1f native: 480000 raw rows in each of four native runs" in log
            and "PASS bessel1f wrong phase sign route rejected before object" in log
            and "bessel1f oracle y1f mode 3: 74 values, 48 differ, max abs 1.93e+9, away-from-zero steps 9, near-zero steps 90039, scaled max 2.82e-7" in log, "native float first-order Bessel preserving the pinned double phase")
    require("PASS bessel0 native: 480000 raw rows in each of four native runs" in log
            and "PASS bessel0 wrong coefficient boundary rejected before object" in log
            and "bessel0 oracle y0 mode 2: 50 values, 46 differ, max abs 3.09e-15, away-from-zero steps 35" in log, "native binary64 order-zero Bessel with independent root-sensitive diagnostic")
    require("PASS lgammal native: 480024 raw rows in each of four native runs" in log
            and "PASS lgammal ABI: strong exported __lgammal_r and co-addressed public weak lgammal_r" in log
            and "PASS lgammal wrong binary80 input tag rejected before object" in log
            and "lgammal oracle mode 3: 198 values, 183 differ, max encoding distance 22, sign mismatches 0" in log, "native full-width x87 log-gamma and signed output")
    require("PASS lgammar native: 720000 raw rows in each of four native runs" in log
            and "PASS lgammar ABI: archive hidden strong and interpreter-local bodies; co-address public weak aliases" in log
            and "PASS lgammar wrong reflected quadrant rejected before object" in log
            and "lgammar oracle binary32 mode 3: 156 values, 111 differ, max encoding distance 39, sign mismatches 0" in log, "native reentrant log-gamma and GNU alias ABI")
    require("PASS complex80 inverse tangent compatibility: 480000 two-component raw rows in each of four native runs" in log
            and "complex80 inverse tangent: positive real 2^-200 rounds to zero through CMPLXF" in log, "pinned inverse complex tangent binary32 narrowing")
    require("PASS complex80 inverse sine compatibility: 480000 two-component raw rows in each of four native runs" in log
            and "complex80 inverse sine: casinl at real 2^600 has a nonfinite imaginary component across the pinned csqrtl narrowing" in log, "pinned inverse complex sine mixed-width compatibility")
    require("PASS complex80 inverse cosine compatibility: 480000 two-component raw rows in each of four native runs" in log
            and "complex80 inverse cosine: negative imaginary zero selects the lower cut; casinl narrowing yields nonfinite at real 2^600" in log, "pinned inverse complex cosine and signed branch cut")
    require("PASS ctanh native: 720000 raw comparisons each on static and same-PIE native runtimes" in log
            and "PASS ctanh infinity routed to NaN mutation rejected before object" in log, "complex tangent and hyperbolic tangent")
    require("PASS catanh native: 720000 raw comparisons each on static and same-PIE native runtimes" in log
            and "PASS catan pinned pole, large-input NaN and tiny cancellation limits" in log
            and "PASS actual catanh component and packed lane mutations rejected before object" in log,
            "complex inverse tangent arithmetic and checked hyperbolic rotation")
    require("PASS pow80 native: 480000 raw rows in each of four native runs" in log
            and "PASS pow80 wrong antilog index rejected before object" in log
            and "pow80 oracle mode 2: 162 values, 36 differ, max encoding distance 355" in log, "native binary80 power and independent approximation diagnostic")
    require("PASS exp10l native: 480000 raw rows in each of four native runs" in log
            and "PASS exp10l pow10l weak co-address in static and dynamic ELF" in log
            and "PASS exp10l wrong final table slot rejected before object" in log, "native binary80 decimal exponential and alias")
    require("PASS cpowl native: 240000 raw rows in each of four native runs" in log
            and "PASS cpowl ordered comparison native negative:" in log
            and "PASS cpowl full-width base survives to logarithm, final exponential narrows" in log, "native binary80 complex power with pinned final precision")
    require("PASS casin native: 720000 raw comparisons each on static and same-PIE native runtimes" in log
            and "PASS casin signed-zero cut mutation rejected before object" in log
            and "PASS casin large finite overflow and cacosh upper/lower signed-zero branch cuts" in log, "native complex inverse circular family")
    require("PASS gamma80 native: 480000 raw rows in each of four native runs" in log
            and "PASS gamma80 wrong polynomial degree rejected before object" in log
            and "gamma80 oracle mode 3: 651 values, 613 differ, max encoding distance 4" in log, "native binary80 gamma and independent approximation diagnostic")
    require("PASS logb80 native: 384000 raw comparisons" in log and "PASS logb80 independent integer exponent 4872 finite records" in log and "PASS logb80 intentional proof failure" in log, "x87 exponent results and independent integer model")
    require("NaN: 240 exact rows, 720 calls per runtime" in log and "independent cookie close, 600 valid open/write/close lifetimes and global flush" in log, "ISO NaN constructors and independent FILE close/registry progress")
    require("PASS get_current_dir_name: ten exact private-directory rows" in log and "PASS get_current_dir_name: flawed same-device-only approval rejected" in log, "logical cwd and owned fallback")
    require("PASS clog native: 720000 raw comparisons" in log and "PASS clog original complex SDK signatures" in log, "native complex logarithms")
    require("PASS native wide-format allocation for char and wchar destinations:" in log, "native wide scanner allocation")
    require("PASS fma native: 920000 raw comparisons each on static and same-PIE native runtimes" in log
            and "PASS fma independent exact dyadic 39292 finite records; 0 mismatches" in log
            and "PASS fma dropped sticky mutation rejected" in log
            and "PASS fma incorrect one-sided alignment bound rejected" in log, "binary64 fma values, hardware status and executable sticky model")
    require("PASS fmaf native: 920000 raw comparisons each on static and same-PIE native runtimes" in log
            and "PASS fmaf independent exact dyadic 38022 finite records; 0 mismatches" in log
            and "PASS fmaf product operand mutation rejected" in log, "fmaf values, hardware status and executable operand model")
    require("PASS allocating wide destinations in narrow scanf: native shared FILE/string paths" in log
            and "PASS scanf allocation: under-sized wchar extent rejected" in log, "native scanf wide allocation and rollback")
    require("strftime_l: 17376 guarded locale/format cases exact in static and same PIE" in log
            and "strftime_l proof: erroneous current-slot admission and last-byte success rejected" in log, "explicit built-in time locale and timezone name routing")
    require("PASS bsearch halving intentional proof failure" in log and "PASS shared integer scanner: inclusive cutoff" in log,
            "bsearch comparison budget and shared narrow/wide integer cutoff proof controls")
    require("PASS allocated %mc short EOF: unchanged destination" in log and "PASS scanf allocation: one-past-end write index rejected" in log
            and "PASS narrow scanf allocation:" in log, "real assignment-allocation native ownership and precise bounds")
    require("Verus rejected mutated scandir reservation" in log and "Verus rejected mutated scandir callback" in log and "PASS scandir exact 270 allocation failures, 261 successful transfers on both static providers" in log,
            "scandir callback, reservation, 270 allocation-failure witnesses and rollback")
    require("PASS Ethernet: 1352210 bytes;" in log and "Verus rejected mutated Ethernet threshold before emitting object" in log and
            "Verus rejected mutated Ethernet offset before emitting object" in log, "native Ether text/address and real proof controls")
    require("PASS scale32 native: 960000 raw comparisons" in log and "PASS scale32 intentional proof failure" in log,
            "binary32 scale and actual power-of-two word proof control")
    require("LCG48: 123928 exact rows" in log and "LCG48: transition, dyad encoding and seed word mutants rejected." in log,"48-bit POSIX generator and actual proof controls")
    require("PASS native sysinfo native prefix/tail and capacity selectors passed;" in log,"actual sysinfo native SDK and capacity query")
    require("PASS public strong startup GD TLS:" in log and "PASS public startup TLS proof mutations:" in log, "unique strong TLS supplier in real startup ELF dependency scope")
    watch=[json.loads(s) for s in Path("target/tests/busybox-watch.jsonl").read_text().splitlines()]
    require(len(watch)==3 and watch[-1]["applets"]==["watch"] and watch[-1]["scope"]=="original static applet, fixed shell-free system adapter and preopened worker" and {(r["provider"],r["frames"],r["unexpected_command_denied"]) for r in watch[:-1]}=={("musl",2,True),("velc",2,True)}, "original BusyBox two-frame no-title watch with a fixed shell-free worker")
    save(out/"busybox-watch-contained.json",watch)
    require("PASS memcmp AVX2 equality-half swap rejected pre-object" in log and "PASS medium map executable publication offset" in log, "actual SIMD half/allocator geometry proof controls")
    timeout_rows=[json.loads(s) for s in Path("target/tests/busybox-timeout.jsonl").read_text().splitlines()]
    require(len(timeout_rows)==5 and timeout_rows[-1]["applets"]==["timeout"] and timeout_rows[-1]["scope"]=="original static applet, fixture-only pidfd signal adapter" and {(r["provider"],r["case"],r["code"]) for r in timeout_rows[:-1]}=={(p,c,n) for p in ("musl","velc") for c,n in (("fast",7),("slow",79))}, "contained original timeout, fixed pidfd only")
    save(out/"busybox-timeout-contained.json",timeout_rows)
    identity=json.loads(Path("target/tests/busybox-identity.json").read_text())
    require(identity["applets"]==["id","whoami"] and identity["rows"]==9 and identity["scope"]=="synthetic-only wrapped static","BusyBox two additional identity applets with private synthetic identities, not unrestricted execution")
    save(out/"busybox-synthetic-identity.json",identity)
    zlib_report=json.loads(Path("target/tests/zlib.json").read_text())
    require(zlib_report["sdk_objects"]==17 and zlib_report["stream_rows_per_owner_linkage"]==12 and zlib_report["plugin_levels"]==10 and zlib_report["owned_plugin_inode"] and zlib_report["startup_external_needed_tested"] and zlib_report["startup_shared_siblings"]==1,"native zlib cases")
    require("PASS native catalog: same-object static and owned PIE" in log, "owned static/dynamic catalogs with actual bounds and diagnostic controls")
    require("PASS concurrent exit registries: 96 native process runs" in log and "PASS exit registry proof mutation" in log, "quick and normal concurrent exit callback registries")
    require("PASS native mntent: same-object static and owned PIE" in log and "PASS native memory advice: same-object static and owned PIE" in log and "PASS native inotify: same-object static and owned PIE" in log, "private mount, VM and owned filesystem checks")
    require("PASS native file transfer: same-object static and owned PIE" in log, "paired owned regular file transfer and offset behavior")
    require("PASS startup TLS: same PIE initialized executable TLS" in log and "PASS startup TLS proof mutations" in log, "native main/leaf TLS, live DTV bounds and visibility policy")
    require("PASS original SQLite/zlib as indirect sibling dependencies:" in log and "PASS native plugin DAG:" in log and "PASS startup DAG proof controls:" in log,"native branched startup scopes and proof mutations")
    parallel = json.loads((targets/"tests/gnu-make/parallel.json").read_bytes())
    rows = parallel["rows"]
    require("PASS GNU Make recursive -j2: real shared pipe descriptors" in log and
            {(v["form"],v["provider"]) for v in rows} == {(f,p) for f in ["static","owned"] for p in ["musl","velc"]} and
            len(rows) == 4 and all(v["unpaired_worker_exit"]==54 and v["partial_exit"]==2 for v in rows) and
            len({v["original_make_sha256"] for v in rows if v["form"]=="owned"})==1,
            "recursive jobserver, child failure and identical PIE ownership")
    save(out/"gnu-make-parallel.json",parallel)
    require("PASS hex tiny precision: 4080 exact" in log,"binary64 and binary80 hexadecimal format output")
    require("PASS GNU Make 4.4.1: exact cached source, 34 native SDK objects" in log,"original make SDK and real owned child")
    require("PASS native POSIX shm owned exclusive inode" in log,"native named shared-memory lifecycle")
    require("PASS real exec lists and fd-based replacement:" in log and "PASS exec-list proof mutations:" in log,"native process replacement families and proof mutations")
    require(all(z in log for z in ("PASS protected function definitions:", "PASS opt-in protected owner:", "PASS protected binding proof controls:")), "defined protected function lookup, relocation owner profiles and controls")
    require("PASS runtime shared-object graph:" in log and "PASS RTLD_LOCAL runtime SQLite/zlib:" in log and "PASS runtime graph proof controls:" in log,"runtime native group binding, ordering, original shared libraries and live proof controls")
    require("PASS startup forest:" in log and "PASS startup forest proof controls:" in log and
            "PASS native runtime dlopen chain on exactly 16 KiB" in log and
            "PASS stock SQLite and zlib as two real startup DSOs:" in log, "native multiple-root loader and original-library workloads")
    require("PASS startup private TLS:" in log and "PASS startup TLS proof controls:" in log, "ordered startup module IDs and independent local TLS storage")
    require("PASS native startup chain: 2/3/8 owned" in log and "PASS startup chain proof controls" in log and "PASS zlib startup relay:" in log, "linear sibling startup, actual interposition, original indirect library and proof controls")
    require("PASS startup lifecycle boundary: actual duplicate abs and hook/DT_INIT mismatch refused" in log,
            "ordinary linker lifecycle collision boundary")
    require("PASS ordinary GNU plugin; pinned ambiguous lifecycle relocation admitted, owned refuses" in log,
            "native runtime lifecycle ambiguity boundary")
    require("PASS own-process sched_setaffinity" in log and "PASS full-width sched_setaffinity proof mutation" in log,
            "real private affinity effects and proof of the full unsigned length")
    require("PASS native pthread scheduler setters: live held-worker unchanged ordinary policy/priority" in log
            and "PASS pthread scheduler selector mutation rejected before object" in log,
            "native controlled scheduler updates on a held worker")
    require("PASS native killpg: private owned process group signal-zero probes and negative range" in log
            and "PASS killpg wrong group sign rejected before object" in log,
            "native private group signal-zero kernel probe and exact sign rejection")
    require("PASS startup sibling: exact main and leaf ownership/constructor order" in log and "PASS initial dependency proof mutations" in log, "native $ORIGIN startup DSO and refusal controls")
    save(out/"zlib.json", zlib_report)
    require("PASS Lua 5.4.7: 30 unmodified production objects" in log, "native Lua VM and original upstream")
    require("PASS native clock/difftime: owned static and PIE" in log, "native CPU clock and independent rounding outcomes")
    lua_report=json.loads(Path("target/tests/lua.json").read_text())
    require(lua_report["sdk_objects"]==30 and "upstream/testes/pm.lua" in lua_report["scripts"] and len(lua_report["links"])==4 and not lua_report["full_lua_cli"],"scope of Lua embedding")
    require(len(lua_report["objects"]) == len({name for name,_ in lua_report["objects"]}) == 30 and all(re.fullmatch(r"[0-9a-f]{64}", digest) for _,digest in lua_report["objects"]), "actual 30 unique hashed Lua objects")
    save(out/"lua.json",lua_report)
    lua_cli=json.loads(Path("target/tests/lua-cli.json").read_text())
    require(lua_cli["production_source_objects"]==33 and len(lua_cli["rows"])==38 and len(lua_cli["sources"])==33 and lua_cli["same_pie"] and not lua_cli["full_lua_test_suite"] and "PASS original Lua CLI: 33 untouched" in log,"all original Lua interpreter and library objects, genuine native package load, and explicit upstream test scope")
    save(out/"lua-cli.json",lua_cli)
    stock=json.loads(Path("target/tests/lua-cli.json.stock.json").read_bytes())
    suites=stock["suite_results"]
    require(set(suites)=={"math","pm","tpack","sort","strings","literals"} and all(
        set(rows)=={"musl","velc","musl-pie","velc-pie"} and all(
            row["exit"]==(1 if name in ("strings","literals") and side.startswith("musl") else 0)
            for side,row in rows.items()) for name,rows in suites.items()) and "Stock Lua: four-way math/pm/tpack/sort pass;" in log,"original Lua modules and exact pinned-locale limits")
    save(out/"lua-stock.json",stock)

    require("PASS page-backed realloc: common native prefix" in log and "PASS page growth rounding mutation" in log,"large realloc kernel move, fallback and rollback on real mappings")
    require("PASS allocator native alignment: 15551" in log,"memalign/valloc bounded separate outputs, feature profiles and live proof negative")
    require("PASS allocator contention mutations: wrong task lane" in log,"real allocator lane, tag and retention proof negatives")
    require("PASS stock SQLite index workload:" in log and log.count("PASS native exact map cache (pool):") == 2 and log.count("PASS native exact map cache (direct):") == 1 and "PASS both allocator configuration inversions rejected" in log, "actual SQLite workload and bounded medium mapping reuse")
    require("PASS small allocation surge:" in log and "PASS small allocation surge proof controls:" in log, "bounded two-class surge, inherited slots and live verifier mutations")
    require("PASS ordinary fork allocator: 16 mixed snapshots" in log, "ordinary fork blocks on an active pool, callbacks and private copy-on-write child allocations")
    require("PASS native allocator burst: 120000" in log and "PASS allocator ring/reclamation mutations" in log, "bursts, cross-thread ownership, child ENOMEM, and verified release controls")
    require("PASS uchar: 1112064" in log and "PASS uchar deliberate codec mutations" in log, "all native UTF-16/32 scalars, restart words, and actual proof refusals")
    require("PASS owned filesystem: native xattr and ftw/nftw" in log,"private filesystem paired checks")
    require("PASS pthread paired native: stack-request 196608" in log, "native paired pthread semantics")
    pp_report = json.loads(Path("target/tests/pthread-paired.json").read_text())
    pp_pins = {Path(name).parent.name: pin for pin, name in
               (line.split() for line in Path("tests/pthread-paired/sources.sha256").read_text().splitlines())}
    require(set(pp_pins) == set(pp_report["suites"]) == {"pdefault", "pshared-barrier"}, "paired thread fixture inventory")
    for name, status in (("pdefault", 70), ("pshared-barrier", 71)):
        row = pp_report["suites"][name]
        require(row["source"] == pp_pins[name] == digest(Path(f"tests/{name}/smoke.c"))
                and row["results"] == {f"{provider}-{form}": status
                                      for provider in ("musl", "velc") for form in ("static", "owned")},
                f"{name} pinned paired-thread execution")
    require(pp_report["suites"]["pdefault"]["gnu_stack_bytes"] == 196608
            and pp_report["suites"]["pshared-barrier"]["shared_fixture"]
                == "single private memfd, distinct virtual mappings, local fork"
            and pp_report["archive"] == digest(targets / "velc/libvelc.a")
            and pp_report["interpreter"] == digest(targets / "velc/libc.so"), "actual pthread release ownership")
    save(out / "pthread-paired.json", pp_report)
    require("PASS perror: 220 paired" in log, "native perror orientation and output")
    require("PASS loader intentional proof failure, no emitted object" in log, "loader proof control")
    require("PASS static PIE driver:" in log and "PASS static PIE controls:" in log,
            "PIE native SDK, ELF rejection and RELRO")
    require(log.count("PASS log: 267744 exact") == 2 and "rejected decimal exponent-as-terminator mutation" in log, "log and short decimal controls")
    require("PASS optimized pow: 520000 native states exact" in log,"actual native pow return and flags across MXCSR environments")
    require(log.count("PASS static pow: exact output vs musl") == 2, "native pow actual comparison")
    require(log.count("PASS tmpfile rollback") == 2 and log.count("PASS wmem: 262852") == 2, "tmpfile failure and native wide memory")
    require("9120" in log and "PASS actual floating staged-rounding mutation rejected" in log, "narrow floating conversion parity controls")
    require(log.count("PASS binary64 hex sticky: 960") == 2, "hex formatter masked floating status and controls")
    require("PASS wide table partition: gap rejected" in log, "static concrete Unicode table precondition")
    require(log.count("pinned upstream and 16 KiB native pthread binary80 cases passed") == 2 and
            log.count("private-interpreter SDK binary80 smoke passed") == 2 and
            "native static and interpreter scan80, distinct IEEE witness and guarded 16KiB stack passed" in log,
            "true binary80 all-policy stack, real ELF ABI and FILE/string scanner gates")
    require("174804 compared 0 differences" in log and "upstream oracle: two identical pinned diagnoses" in log and "native strptime header and owned static/interpreter SDK smoke passed" in log,"strptime live records, preserved musl deviations and ABI")
    require("PASS glob: 1718 generated/directed native outcomes exact" in log,"pathname callback, append lifetime, noalloc rollback, small stack and dual native linkage")
    require("PASS pthread_atfork: live parent/child/failure callback snapshots" in log,"native handler ordering, failure and both linkages")
    suites = ("alloc stdio intparse streams posix linux sync getopt dirfd ctype sort integer net "
              "timing paths sigmask env dirlife unlocked buffer seek lines fsmeta vector civil jump math round timezone fnmatch temp decomp msg readbuf scan mb sigwait float process fpos fenv wide locale execpath pattr thread_meta identity spawn rng procfd strftime accounts sqrt trig32 float32 trig exp fmod event popen regex regex_cross tmpfile wmem float_sticky wctype atan pow log scale netdb termios fsstat search avl random legacyip iconv").split()
    require(all(log.count(f"PASS static {name}: exact output vs musl") == 2 for name in suites),
            "static C dual-runtime tests")
    require(log.count("PASS RNG: paired deterministic streams") == 2 and
            log.count("PASS strftime: 303849000") == 2, "RNG and format differentials")
    require(log.count("PASS upstream functional swprintf:") >= 2, "pinned swprintf static and owned PIE")
    require("PASS native fopencookie:" in log, "native cookie callback behavior, retry and rollback")
    require(log.count("PASS native stdio_ext: 19 FILE state, 28 direction, 21 borrowed window records and fpurge weak identity, static and owned") == 2, "native stdio extension FILE evidence")
    require(log.count("PASS upstream fgetwc-buffering:") >= 2, "pinned fgetwc-buffering static and owned PIE")
    require(log.count("PASS native wide binary80 printf: owned interpreter") >= 1, "owned wide binary80 providers")
    require(log.count("PASS native wide positional printf: owned interpreter") >= 1, "owned positional wide providers")
    require("PASS native default stdio: pipe/PTY/read ahead/capacity" in log, "native default FILE buffering and exit routing")
    require("PASS native default stdio fread readv:" in log, "caller/default cache readv partition")
    require("PASS native stdio fast lock:" in log, "real contended/recursive stream locks and fork/TLS paths")
    require("PASS native wide scanf: 411 exact records" in log, "wide input fixture and owned ABI")
    require("PASS native wide scanf fenv: 312 exact" in log, "native wide float input all rounding modes")
    require("PASS lazy wide scanf: 4 MiB valid input" in log, "heapless prefix and guarded wide-string scanf")
    for mode in ("static", "pie"):
        require(f"PASS upstream fwscanf: unmodified pinned {mode}" in log, "upstream wide input " + mode)
    require(log.count("PASS native fwprintf: owned interpreter") >= 1, "owned oriented wide printf providers")
    require(log.count("PASS native wide FILE: owned interpreter") >= 1, "owned wide stream providers")
    require(log.count("PASS native swprintf: owned interpreter") >= 1, "owned wide formatter providers")
    require(log.count("PASS native memstream: owned interpreter") >= 1, "owned memory stream pair")
    require(log.count("PASS upstream fgets-eof:") >= 2, "pinned fgets-eof static and owned PIE")
    require(log.count("PASS upstream functional memstream:") >= 2, "pinned memstream static and owned PIE")
    require(log.count("PASS upstream functional fscanf:") >= 2 and
            log.count("PASS upstream functional ungetc:") >= 2, "pinned scanf/ungetc static and owned PIE")
    require(log.count("PASS native floating FILE scan: owned interpreter") >= 1, "owned binary32/64 stream scan")
    require(log.count("PASS native file scan: owned interpreter") >= 1, "owned stream scan providers")
    for check in ("PASS signal delivery", "PASS allocated formatting", "PASS stdio fault injection"):
        require(log.count(check) == 2, check)
    require(log.count("PASS mb streaming comparator: bit/short/exit/stderr/timeout/paired-failure/ENOSPC/tail controls") == 2,
            "both static profiles rejected the independently injected stream mismatches")
    save(out / "static-stream-comparisons.json", {
        profile: checked_static_streams(targets / "tests" / (profile + "-scratch-receipts"))
        for profile in ("velc", "sse2")
    })
    require(log.count("PASS UTC conversion: 332216") == 2 and "PASS IEEE bits: 1024200" in log,
            "native UTC conversion records and IEEE floating environment")
    require("PASS IEEE rounding: 969600" in log, "floating-point rounding status")
    require(log.count("PASS POSIX TZ: 26") == 2 and log.count("PASS fnmatch: 2002656") == 2,
            "explicit timezone and patterns")
    require(log.count("PASS temporary creation:") == 2, "exclusive creation and entropy failures")
    require(log.count("PASS TZif: seven pinned zone files") == 2 and
            log.count("PASS sscanf: 12663") == 2 and "PASS IEEE decomposition: 1200000" in log,
            "calendar, scanner, IEEE decomposition")
    require(log.count("PASS multibyte: 9892625") == 2 and
            log.count("PASS wide: 268854") == 2 and
            log.count("PASS binary64 formatted output: 14960") == 2, "conversion matrix")
    require(log.count("PASS built-in locales: 2793")==2 and
            log.count("PASS pthread attributes:")==2,
            "builtin locale and thread attributes")
    require("PASS SDK live layout: 218" in log,"three-way candidate header layout")
    require("PASS ctype:" in log and "PASS qsort:" in log and "dirent guard:" in log,
            "integrated classification, comparison and directory record guard")
    require("PASS SDK ABI:" in log and "PASS SDK driver:" in log, "native SDK headers and driver")
    require("PASS independently pinned SDK constants: 4 exact values and int types" in log
            and "PASS SDK negative: all four independent constant omissions rejected" in log,
            "independently sourced SDK constants, including missing-candidate controls")
    require(log.count("PASS network:") == log.count("PASS integer ABI:") == 2, "network and integer checks")
    require("PASS static image:" in log, "static PHDR, TLS and environment")
    require("PASS error strings:" in log, "C locale error strings")
    require("static C + C++ differential and ELF binding: PASS" in log, "CRT")
    strings = [int(n) for n in re.findall(r"PASS: (\d+) (?:checks|assertions);", log)]
    require(len(strings) >= 3, "string checks")
    binary = re.search(r"PASS binary memory: (\d+) assertions", log)
    require(binary, "binary memory checks")
    arch = {}
    for name, suffix in [("velc", ""), ("sse2", "-sse2"), ("avx2", "-avx2")]:
        tree = targets / name
        diff = targets / "tests" / ("diff" + suffix)
        inventory = {"crt1.o", "rcrt1.o", "libvelc.a", "libvelc.so", "entry.o", "Scrt1.o", "libc.so"}
        for _, emitted, normal, member in PROFILE.values():
            inventory.update((emitted, normal, member))
        artifacts = {p: digest(tree / p) for p in sorted(inventory)}
        for _, emitted, normal, member in PROFILE.values():
            require(artifacts[emitted] == artifacts[normal] == artifacts[member],
                    name + " " + emitted)
        require(artifacts["libvelc.so"] in (diff / "inputs.txt").read_text(), name + " DSO hash")
        hosts = {}
        for h in ["glibc", "musl"]:
            result = (diff / f"candidate-{h}-host.log").read_text()
            require(result.startswith("PASS memcpy="), "memory differential")
            hosts[h] = {k: int(v) for k, v in re.findall(r"(\w+)=(\d+)", result)}
        values = (diff / "musl.values").read_bytes()
        require(values == (diff / "candidate.values").read_bytes() ==
                (diff / "candidate-musl.values").read_bytes(), "byte differences")
        verifiers = {}
        for crate, (report, _, _, _) in PROFILE.items():
            key = "core" if crate == "velc" else crate.removeprefix("velc_")
            d = json.loads((tree / report).read_text())
            stats = d["verification-results"]
            require(stats["success"] and not stats["errors"] and
                    stats["is-verifying-entire-crate"], key)
            verifiers[key] = {"verified_units": stats["verified"], "errors": stats["errors"]}
        interp=json.loads((targets/"tests"/f"{name}-loader"/"report.json").read_text())
        replay=interp.get("plugin_loading",{})
        require(set(replay.get("profiles",{}))=={"gnu","both"} and
                replay.get("unresolved_rollbacks_per_run")==36 and
                {"three_image_inodes","RELRO","W^X","no_foreign_file_mapping","LOCAL_to_GLOBAL"}
                <=set(replay.get("checks",[])) and
                all(len(replay[k])==64 for k in ["native_sha256","static_sha256","dynamic_sha256"]),
                name+" local DSO loading and rollback")
        require(interp["provider_sha256"]==artifacts["libc.so"] and
                interp["startup_sha256"]==artifacts["Scrt1.o"] and
                set(interp["application_profiles"])=={"smoke","info","noplt","pic","plain","copy"} and
                set(interp["native_links"])=={"sdk","split","native","native-copy"} and
                len(interp["application_profiles"]["copy"]["object_copies"])>=10 and
                len(set(interp["rejected"]))==22 and "RELRO" in interp["inspected"] and
                "no_foreign_file_mapping" in interp["inspected"],name+" runtime binding")
        arch[name] = {
            "owned_interpreter": interp,
            "verus": verifiers,
            "artifact_sha256": artifacts,
            "memory_cases_by_host": hosts,
            "exact_memcmp_mismatch_values_on_each_host": len(values.splitlines()),
        }
    for n in ("smoke", "c11", "tsd", "wait", "once", "sem", "file"):
        require(log.count(f"PASS native thread {n} all 5 link/provider modes")==3, "thread modes: "+n)
    require(log.count("PASS native concurrent mapped TLS and unsupported model rollback")==3,
            "live dynamic TLS on all ISA profiles")
    upstream_summary={}
    for name in ("velc","sse2","avx2"):
        upstream_summary[name]={}
        for suite,count in (("core",4),("expanded",29),("functions",96),("regression-values",14),("runtime-edge",9),("isolated-abi",12)):
            root=targets/"tests"/("upstream-"+name)
            filename=Path((root/(suite+".latest")).read_text().strip())
            subprocess.run([sys.executable, "tests/upstream/check.py", "--suite", suite,
                            "--verify-report", str(filename)],check=True)
            report=json.loads(filename.read_text())
            require(report["ok"] and len(report["cases"])==count, "strict upstream coverage")
            for artifact in ("libc.so","libvelc.a","crt1.o"):
                require(digest(filename.parent/"candidate"/artifact)==arch[name]["artifact_sha256"][artifact],
                        name+" upstream used different "+artifact)
            upstream_summary[name][suite]={"passed":count,"upstream_commit":report["upstream_commit"],
                 "reference_sha256":report["baseline_sha256"],"case_ids":sorted(report["cases"])}
        pleval_root = (targets/"tests"/("upstream-"+name)).resolve()
        pleval_receipt = Path((pleval_root/"pleval-static.latest").read_text().strip()).resolve()
        require(pleval_receipt.is_relative_to(pleval_root) and pleval_receipt.name == "report.json",
                name + " hidden pleval receipt ownership")
        subprocess.run([sys.executable, "tests/pleval-static/canonical.py", "--profile", name,
                        "--candidate", str(targets/name), "--verify-report", str(pleval_receipt)], check=True)
        pleval = json.loads(pleval_receipt.read_text())
        released = arch[name]["artifact_sha256"]
        bound_pleval = pleval["stage"]["artifact_sha256"]
        for filename in ("crt1.o", "libvelc.a", "libc.so", "libvelc.so", "pleval.o",
                         "pleval-rustc.o", "pleval-verification.json"):
            require(bound_pleval[filename] == released[filename], name + " hidden pleval used a different " + filename)
        require(log.count(f"PASS fixed hidden pleval static {name}: 1 upstream role and 44 owned checks") == 1,
                name + " actual hidden pleval comparison")
        upstream_summary[name]["pleval-static"] = {
            "passed": 1, "upstream_commit": pleval["upstream_commit"],
            "reference_sha256": pleval["baseline_sha256"], "case_ids": [pleval["role"]],
            "owned_checks": 44, "abi": pleval["stage"]["abi"],
            "receipt_sha256": digest(pleval_receipt),
        }
    for name in ("velc", "sse2", "avx2"):
        for suite in ("regression-values", "runtime-edge", "isolated-abi"):
            require(log.count(f"PASS upstream strict {suite} {name}") == 1,
                    name + " actual strict pinned comparison: " + suite)
    require(log.count("PASS fixed musl vs static and static PIE entry only; 100 full and 28 request-free dynamic cases") == 1
            and log.count("PASS cond entry deadline upper-bound proof mutation: exact rejection and no object") == 1,
            "native pending deferred cancellation before admission, and live deadline proof control")
    require(log.count("PASS native wide cache: 2496 guarded prior records, 74 retained pinned errno differences") == 1
            and log.count("PASS wide cache commit: retained-cursor mutant rejected at exact advance postcondition, no object") == 1,
            "native wide FILE bounded cursor and live verifier mutation")
    for marker in (
            "PASS fgetws: 1092 guarded return, cursor, terminator and errno records",
            "PASS fgetws: unchanged-index mutant rejected at exact step postcondition, no object",
            "PASS numeric public forward hostent: 96 no-I/O owned PIE cases, exact capacity and redzones",
            "PASS four owner/live scheduling queries: writes, policy, signal mask, and errno",
            "PASS pthread schedule query mutation: zeroing the selected thread word fails proof and emits no object",
            "PASS read-only affinity: 32 cases per arm, two wrappers per case",
            "PASS affinity-query offset mutation (exact rejection and no object)",
            "PASS affinity-query errno mutation (exact rejection and no object)",
            "PASS COPY app-slot rejected by copy_plan (exit 1, no object)",
            "PASS COPY provider-size rejected by related (exit 1, no object)",
            "PASS adjtime NULL-only read queries on same immutable owned PIE; both wrong-owner controls rejected",
            "PASS fputws: 480 guarded fixed-reference records; payload, return, position, stream status and errno",
            "PASS fputws: bounded short-end mutant rejected at exact interval postcondition, no object",
            "PASS local reverse hostent synthetic no-answer: 96 exact records; hard errors and public controls retained",
            "PASS reverse hostent hard-error mutation: exact proof rejection, no object",
            "PASS reverse hostent terminator mutation: exact proof rejection, no object",
            "PASS addrinfo slot rejects a different in-row service index (exit 1, no object)",
            "PASS named reopen: 2 expected input ESPIPE cases, same static C object and same PIE bytes",
            "PASS named reopen: seekable and EIO, cookie, memory controls remain unchanged",
            "PASS named reopen: non-ESPIPE and non-FD admission mutants rejected, no objects",
    ):
        require(log.count(marker) == 1, "one exact scoped recipe outcome: " + marker)
    save(out/"upstream.json",upstream_summary)
    gaps = json.loads((Path((targets / "velc/latest-audit").read_text().strip()) / "gaps.json").read_text())
    public = {}
    for kind, group in gaps["surfaces"].items():
        require(not (group["extra"] or group["changed"] or group.get("dynamic_metadata_changed")), kind)
        public[kind] = {"implemented_names": group["candidate_symbols"],
                        "reference_names": group["reference_symbols"],
                        "missing_names": len(group["missing"])}
    save(out / "symbol-gaps.json", gaps)
    coaddress = json.loads((Path((targets / "velc/latest-audit").read_text().strip()) / "coaddress.json").read_text())
    require(coaddress["candidate_sha256"] == digest(targets / "velc/libc.so"), "co-address census for wrong owned DSO")
    save(out / "coaddress.json", coaddress)
    base = arch["velc"]["artifact_sha256"]
    for profile in ("sse2", "avx2"):
        other = arch[profile]["artifact_sha256"]
        for crate, (_, emitted, _, _) in PROFILE.items():
            if crate == "velc":
                continue
            same = base[emitted] == other[emitted]
            require(same == (profile != "sse2" or crate != "velc_alloc"),
                    f"{profile}: unexpected common object change or missing direct allocator: {crate}")
    require("PASS 12 distinct ordinary math, byte-search and allocation addresses; 5632 independent signed cell values" in log and "PASS nearest-cell proof denies comparing other candidate distances to the wrong input" in log, "distinct C entries and checked numeric rounding cells")
    require("PASS res_mkquery: 1386 private buffer cases, four live forms and two fixed-clock static forms" in log and "PASS query image rejects exact-fit refusal, wrong clock fold and wrong header field" in log, "native memory-only query image and real proof controls")
    require("Quotient alignment proof rejects shifting one bit short" in log, "exact numeric condition on the actual scaled divisor")
    require("PASS distinct native seek/tell families:" in log, "distinct native seek/tell ABI with locked cursor")
    require("dn_comp: 5760 ordinary synthetic name/table/capacity rows exact in static and same PIE" in log, "normal owned DNS wire-name compression coverage")
    require("PASS four environment data symbols: one native strong + three weak ELF aliases" in log,"environment ELF alias matrix")
    require("PASS original BusyBox awk: 28 structured stdin comparisons" in log and
            "PASS corrupted byte-index arithmetic refused" in log,
            "original awk and actual opaque-byte indexing verifier negative")
    require(log.count("PASS owned executable GNU RELRO page-tail compatibility")==3 and
            "PASS main GNU RELRO page-tail completeness:" in log, "normal GNU main-page padding on three CPU builds and proof negative")
    for tag in ("pinned-velc-static", "pinned-velc-pie", "owned-static-pie"):
        require("PASS "+tag+"\n" in log,"pinned original musl CRT/supplied main: "+tag)
    require("PASS incorrect conventional CRT envp stride rejected before object emission" in log, "ordinary CRT stride proof control")
    require("PASS ordinary CRT weak hooks:" in log, "real weak default and strong crti/crtn fragment override")
    other_stage = targets/"getdelim-musl126"
    require("PASS opt-in getdelim 1.2.6 profile: 16366 held-out rows" in log and
            "384 explicitly pinned signed-char differences" in log and
            "PASS getdelim policy pair:" in log, "separate getdelim policies must both execute")
    subprocess.run([sys.executable,"tests/fgetln/profile-pair.py",targets/"velc",other_stage],check=True)
    subprocess.run(["sha256sum","-c","--quiet","SHA256SUMS"],cwd=other_stage,check=True)
    save(out/"getdelim-policy.json", {"feature":"getdelim (including weak __getdelim) x86_64 high-byte delimiters", "default":"POSIX unsigned-byte",
        "default_fixture":{"reference_exact":640,"known_reference_differences":384},
        "named_profile":"getdelim-musl126", "named_fixture":{"reference_exact":1024,"held_out_reference_exact":16366},
        "getdelim_musl126_inputs":json.loads((other_stage/"sdk-build-inputs.json").read_text()),
        "scope":"Two tested delimiter policies, not full libc compatibility or four ISAs."})
    stdio_stage = targets/"stdio-musl126"
    require("PASS three distinct stdio policies:" in log, "combined stdio profile must really execute")
    subprocess.run([sys.executable,"tests/stdio-alias-policy/full-profile.py",targets/"velc",other_stage,stdio_stage],check=True)
    subprocess.run(["sha256sum","-c","--quiet","SHA256SUMS"],cwd=stdio_stage,check=True)
    save(out/"stdio-alias-policy.json", {"named_profile":"stdio-musl126","limits":"High-byte delimiter plus nine unlocked aliases only; not exhaustive libc compatibility or a new ISA.",
         "compiled_inputs":json.loads((stdio_stage/"sdk-build-inputs.json").read_text())})
    require("3 synthetic network-number misses, 3 actual numeric fallbacks, 9 cache hits" in log, "original BusyBox numeric fallback with the reference-empty netdb disposition (not database resolution)")
    require("PASS memcmp/bcmp earliest mismatch lane: 85360 89c3280be19d4968" in log and
            "PASS reverse mismatch-lane priority rejected" in log, "proved 64-byte lane localization and native signed-position oracle")
    ledger = json.loads((targets/"velc/proof-ledger.json").read_text())
    for witness in ("PASS XSI signal legacy wrappers:", "PASS XSI restart edit:", "cancel lease: pending-only; cleanup retirement; join/reap", "Finite decimal division: 5600"):
        require(witness in log, "scoped native and proof feature witness: "+witness)
    require("PASS local SDK bundle: identical archives" in log,"relocated SDK package and real negative controls")
    require(ledger["schema"] == 2 and all("entry_origin" in v for v in ledger["symbols"].values()), "per-symbol native origin")
    require("PASS live ELF symbol origin:" in log, "actual symbol ownership negative controls")
    save(out / "proof-ledger.json", ledger)
    sdk = json.loads((targets / "tests/sdk/sdk.json").read_text())
    require(set(sdk["checked_declarations"]) | set(sdk["not_public_declarations"]) ==
            set(Path("abi/musl/static.txt").read_text().split()), "public declaration inventory")
    require(f'{len(sdk["checked_declarations"])} native declarations, {len(sdk["records"])} records vs musl' in log,
            "ABI records match current SDK log")
    layout=Path("abi/musl/layout-x86_64.tsv").read_bytes()
    require(len(layout.splitlines())==218, "layout record count")
    for profile in ("exec","pie","dynamic"):
        require((targets / "tests/sdk" / ("layout-"+profile+".tsv")).read_bytes()==layout,
                f"native SDK layout {profile}")
    sdk["linked_layout"]={"records":218,"sha256":sha256(layout).hexdigest(),
                          "profiles":["ET_EXEC","static PIE","own interpreter PIE"]}
    save(out / "sdk.json", sdk)
    inventory = [Path(x) for x in run("git", "ls-files", "-z").split("\0")
                 if x and not x.startswith("evidence/")]
    require(all(p.is_file() and not p.is_symlink() for p in inventory), "tracked source inventory")
    hashes = "".join(f"{digest(p)}  {p.as_posix()}\n" for p in sorted(inventory))
    (out / "source.sha256").write_text(hashes)
    if "PASS BusyBox 1.37.0 echo:" in log:
        report=json.loads((targets/"tests/busybox-echo/report.json").read_text())
        require(report["archive_sha256"] == arch["velc"]["artifact_sha256"]["libvelc.a"]
                and report["crt_sha256"] == arch["velc"]["artifact_sha256"]["crt1.o"]
                and len(report["observations"])==9 and report["missing_archive_control"]
                and report["upstream_commit"]=="be7d1b7b1701d225379bc1665487ed0871b592a5",
                "BusyBox echo proof of artifact binding")
        save(out / "busybox-echo.json",report)
    require("PASS BusyBox 1.37.0 echo:" in log, "BusyBox single application")
    require("PASS BusyBox 1.37.0 cat,echo,false,true:" in log, "BusyBox multi application")
    report=json.loads((targets/"tests/busybox-basic/report.json").read_text())
    current=arch["velc"]["artifact_sha256"]
    require(report["archive_sha256"] == current["libvelc.a"] and
            report["crt_sha256"]==current["crt1.o"] and
            report["applets"]==["cat","echo","false","true"] and
            len(report["observations"])==18 and report["missing_archive_control"] and
            report["upstream_commit"]=="be7d1b7b1701d225379bc1665487ed0871b592a5",
            "BusyBox basic binding")
    save(out / "busybox-basic.json",report)
    suite = "basename cat cut dirname echo false fold head pwd readlink realpath sleep sort tail tee tr true uniq wc".split()
    report=json.loads((targets/"tests/busybox-utilities/report.json").read_text())
    require(report["archive_sha256"] == current["libvelc.a"] and
            report["crt_sha256"] == current["crt1.o"] and report["applets"] == suite and
            len(report["observations"]) == 56 and report["missing_archive_control"] and
            report["upstream_commit"]=="be7d1b7b1701d225379bc1665487ed0871b592a5" and
            "PASS BusyBox 1.37.0 " + ",".join(suite) + ": 56 cases" in log,
            "BusyBox utilities binding")
    save(out / "busybox-utilities.json", report)
    suite = "ascii base32 base64 basename bunzip2 bzcat bzip2 cat chmod cksum clear cmp comm cp cut dd dirname dos2unix du echo expand factor false fold gunzip gzip head hexdump link ln lzma md5sum mkdir mkfifo mv nl od paste printenv pwd readlink realpath rev rm rmdir sha1sum sha256sum sha512sum sleep sort split strings sum tac tail tee touch tr true truncate tsort uname unexpand uniq unix2dos unlink unlzma unxz usleep wc which xxd xz zcat".split()
    report=json.loads((targets/"tests/busybox-field/report.json").read_text())
    require(report["archive_sha256"] == current["libvelc.a"] and
            report["crt_sha256"] == current["crt1.o"] and report["applets"] == suite and
            len(report["observations"]) == 156 and report["missing_archive_control"] and
            report["upstream_commit"]=="be7d1b7b1701d225379bc1665487ed0871b592a5" and
            report["no_host_libc"] and report["identical_inputs"] and
            {r["applet"] for r in report["observations"]} == set(suite) and
            sum(bool(r["fixture_state"]) for r in report["observations"]) >= 20 and
            "PASS BusyBox 1.37.0 " + ",".join(suite) + ": 156 cases" in log,
            "BusyBox extended static link, comparison and file effects")
    save(out / "busybox-field.json",report)
    for profile,names,count in (("basic",["cat","echo","false","true"],18),("field",suite,156),("field-gnu",suite,156)):
        bb=targets/"tests"/("busybox-dynamic-"+profile)
        dynamic=json.loads((bb/"report.json").read_text())
        owners=json.loads((bb/"provider-maps.json").read_text())
        absent=json.loads((bb/"missing-interpreter.json").read_text())
        copies=sorted(re.findall(r'R_X86_64_COPY\s+[a-f0-9]+\s+(\S+)', run("readelf", "-Wr", str(bb/"elf"))))
        if profile=="field-gnu":
            require({"stdout","stdin","stderr","__environ","optarg","optind"}<=set(copies) and
                    dynamic["app_code_model"]=="-fPIE", "GNU-only field PIE COPY globals")
        else:
            require(not copies and dynamic["app_code_model"]=="-fPIC","PIC no-copy field controls")
        dynamic["copy_globals"]=copies
        require(dynamic["identical_elf"] and dynamic["missing_provider_link_control"] and
                dynamic["upstream_commit"]==report["upstream_commit"] and
                dynamic["velc_loader_sha256"]==current["libc.so"] and
                dynamic["musl_loader_sha256"]==arch["velc"]["owned_interpreter"]["reference_sha256"] and
                dynamic["applets"]==names and len(dynamic["observations"])==count and
                {r["applet"] for r in dynamic["observations"]}==set(names) and
                (not profile.startswith("field") or sum(bool(r["fixture_state"]) for r in dynamic["observations"])>=20) and
                dynamic["elf_sha256"]==digest(bb/"elf") and not (bb/"gaps.txt").read_text().strip() and
                set(owners)=={"musl","velc"} and all(len(v)==2 for v in owners.values()) and
                absent=={"execve_errno":2} and
                f"PASS dynamic BusyBox 1.37.0: {len(names)} applets, {count} cases" in log,
                "same-BusyBox-ELF interpreter binding: "+profile)
        dynamic["missing_interpreter"]=absent
        dynamic["mapped_owners"]=owners
        save(out/("busybox-dynamic-"+profile+".json"),dynamic)
    wider=json.loads((targets/"tests/busybox-wide/report.json").read_text())
    require(len(wider["applets"]) == 115 and wider["source_provenance"] == "built from pinned git archive"
            and wider["reference"]["status"] == 0 and wider["negative_missing_runtime"]
            and wider["candidate"]["archive_sha256"] == digest(targets / "velc/libvelc.a")
            and f"BusyBox static 115: {len(wider['candidate']['unresolved'])} unresolved, candidate link exit {wider['candidate']['status']}; no execution" in log,
            "wider BusyBox accurately recorded as link-only with negative control")
    save(out / "busybox-115-link.json",wider)
    wide_runtime=json.loads((targets/"tests/busybox-wide-runtime/report.json").read_text())
    require(wide_runtime["success"] is True and len(wide_runtime["selected_applets"]) == 110
        and len(wide_runtime["rows"]) == 129 and all(row["result"]=="matched" for row in wide_runtime["rows"])
        and len(wide_runtime["object_pair"]["applets"]) == 115
        and wide_runtime["object_pair"]["candidate"]["archive_sha256"] == digest(targets/"velc/libvelc.a"),
       "selected wide BusyBox semantics sourced from owned ELF pair")
    save(out / "busybox-115-selected-runtime.json",wide_runtime)
    four=json.loads((targets/"tests/busybox-dynamic-wide/wide-results.json").read_text())
    require(len(four["selected_rows"])==4 and four["elf_sha256"]==digest(targets/"tests/busybox-dynamic-wide/elf")
            and "PASS dynamic wide 115 build, four selected rows" in log,"wide real interpreter")
    save(out / "busybox-115-pie.json",four)
    math_screen=json.loads((targets/"tests/math-upstream/report.json").read_text())
    admitted_math = json.loads(Path("tests/math-upstream/reference.json").read_text())
    expected_clean = len(admitted_math["population"]) - 1 - len(admitted_math.get("additional_diagnostics", {}))
    require(math_screen["candidate_archive_sha256"]==current["libvelc.a"] and math_screen["candidate_interpreter_sha256"]==current["libc.so"]
            and math_screen["silent_four_way_pass_count"] == expected_clean
            and len(set(admitted_math["population"])) == len(admitted_math["population"])
            and math_screen["population"] == sorted(admitted_math["population"])
            and f"PASS raw upstream math: {expected_clean} silent drivers" in log
            and "PASS integer and exponent math: 507648 raw comparisons" in log
            and "PASS mixed precision adjacency: 433920 raw comparisons" in log
            and "PASS binary80 adjacency: 211200 raw comparisons" in log
            and "PASS hypot native: 632448 raw comparisons" in log
            and "PASS cbrt native: 1280000 raw comparisons" in log
            and "PASS near-one native: 2560000 raw comparisons" in log
            and "PASS hyperbolic native: 3840000 raw comparisons" in log
            and "PASS hyperbolic numerical diagnostic " in log
            and "PASS inverse hyperbolic native: 3840000 raw comparisons" in log
            and "PASS remquo native: 1152000 raw comparisons" in log
            and "PASS x87round native: 960000 raw comparisons" in log
            and "PASS round80 native: 480000 raw comparisons" in log
            and "PASS round80 rational oracle 1880 full-precision cases" in log
            and "PASS csqrt native: 720000 raw comparisons" in log
            and "PASS csqrt independent diagnostic 28828 finite-input components" in log
            and "PASS csqrt exact real overflow margin" in log
            and "PASS csqrt original complex SDK signatures" in log
            and "PASS exp2 native: 1520000 raw comparisons" in log
            and "PASS exp2 independent diagnostic 40092 finite inputs" in log
            and "PASS exp2 exact rational real-polynomial intervals" in log
            and "PASS exp2 C99 SDK signatures" in log
            and "PASS sincos native: 1600000 raw comparisons" in log
            and "PASS sincos independent diagnostic 50420 finite outputs" in log
            and "PASS sincos paired SDK signatures" in log
            and "PASS hypot80 native: 384000 raw comparisons" in log
            and "PASS hypot80 independent diagnostic 5774 finite domain cases" in log
            and "PASS hypot80 original cabsl SDK signature" in log
            and "PASS exp80 native: 360000 raw comparisons" in log
            and "PASS exp80 independent diagnostic 5220 finite domain cases" in log
            and "PASS log80 native: 480000 raw comparisons" in log
            and "PASS log80 independent diagnostic 4159 finite domain cases" in log
            and "PASS erf native: 2560000 raw comparisons" in log
            and "PASS erf independent diagnostic 49928 finite domain cases" in log
            and "PASS complex native: 2048000 raw comparisons" in log
            and "PASS complex independent bit oracle 27609 cases" in log
            and "PASS complex original SDK signatures: 16" in log
            and "PASS decomp80 native: 240000 raw comparisons" in log
            and "PASS decomp80 rational oracle 933 full-precision cases" in log
            and "PASS x87round rational oracle 10365 canonical finite cases" in log
            and "PASS powf native: 1707584 raw comparisons" in log
            and "PASS atan32 native: 3532928 raw comparisons" in log
            and "PASS tanf native: 1766464 raw comparisons" in log
            and "PASS tanf independent diagnostic 9116 finite nonzero cases" in log
            and "PASS inverse32 native: 3532928 raw comparisons" in log
            and "PASS atan32 independent diagnostic 17868 finite nonzero domain cases" in log
            and "PASS inverse32 independent diagnostic 10120 finite nonzero domain cases" in log
            and "PASS powf independent diagnostic 6308 finite domain cases" in log
            and "PASS selection native: 1152000 raw comparisons" in log
            and "PASS selection exact-dyadic oracle 32016 raw results" in log
            and "PASS remquo exact rational oracle 10320 signed quotient/remainder cases" in log
            and "PASS inverse hyperbolic numerical diagnostic " in log
            and math_screen["additional_reference_diagnostics"] == admitted_math["additional_diagnostics"]
            and "PASS near-one numerical diagnostic " in log
            and "PASS cbrt independent exact-cube oracle " in log
            and "PASS Lua trig tan: 1224896 raw comparisons" in log
            and "PASS Lua trig inverse: 2454016 raw comparisons" in log
            and "PASS logbase native: 1264896 raw comparisons" in log
            and "PASS independent decimal logbase oracle" in log
            and "PASS scaled exact integer hypot oracle 96800 pairs" in log
            and "PASS binary80 mathematical oracle: 16745 adjacent-value cases, 11 explicit pinned negative-minimum-normal cases" in log
            and "PASS mixed precision independent exact Fraction oracle 12000 cases passed" in log,"native original math drivers")
    save(out / "math-upstream.json",math_screen)

    cxx=json.loads((targets/"tests/cxx-bounded/report.json").read_text())
    require(len(cxx["cases"])==180 and cxx["candidate_archive_sha256"]==current["libvelc.a"] and
            cxx["candidate_interpreter_sha256"]==current["libc.so"] and cxx["no_runtime_not_linkable"] and
            "PASS C++20 bounded ABI: 180 native fixture rows" in log,"real C++ ELF matrix")
    save(out/"cxx-bounded.json",cxx)
    report=json.loads((targets/"tests/rust-std/report.json").read_text())
    require(report["target"]=="x86_64-unknown-linux-musl" and
            report["rustc"]==run("rustc","-V"), "Rust std profile binding")
    for key in ("hello","workload","process"):
        data=report["cases"][key]
        require(("PASS Rust std "+key+":") in log and
                data["candidate_archive_sha256"]==current["libvelc.a"] and
                data["candidate_crt_sha256"]==current["crt1.o"] and
                data["exit_status"]==0 and data["missing_runtime_control"] and
                not data["unresolved_symbols"] and
                data["application_object_sha256"]==digest(targets/"tests/rust-std"/key/"application.o") and
                data["elf_sha256"]["velc"]==digest(targets/"tests/rust-std"/key/"velc") and
                data["elf_sha256"]["musl"]==digest(targets/"tests/rust-std"/key/"musl"),
                "Rust std workload "+key)
    save(out / "rust-std.json",report)
    # Emit a deliberately restricted human-readable result list. Never export
    # launch paths, compiler working directories, environment or host names.
    lines = [line for line in log.splitlines() if re.match(
        r"^(Verus |PASS[: ]|static defined|dynamic defined|FULL_SYMBOL|Exact memcmp|static C \+ C\+\+|(?:c|cxx)/(?:musl|velc) exit=)", line)]
    require(not any(re.search(r"/(?:home|workspace|Users)/", line) for line in lines), "private paths")
    (out / "check.txt").write_text("\n".join(lines) + "\n")
    save(out / "checkpoint.json", {
        "schema": 2,
        "generated_at": datetime.now(timezone.utc).isoformat(timespec="seconds"),
        "stage": "limited-native-thread-and-loader",
        "platform": "Linux x86-64 LP64; static ET_EXEC, static PIE and bounded native dynamic PIE with local DSO TLS and threads",
        "source_manifest_sha256": digest(out / "source.sha256"),
        "source_commit_before_recording": run("git", "rev-parse", "HEAD"),
        "reference": gaps["reference"],
        "tools": {
            "rustc": run("rustc", "--version"),
            "nextest": run("cargo", "nextest", "--version").splitlines()[0],
            "clang_or_gcc": run("cc", "--version").splitlines()[0],
            "verus": d["verus"]["version"], "verus_commit": d["verus"]["commit"],
        },
        "local_subset_check_pass": True, "hosted_ci_validated": False,
        "production_ready": False, "full_compatibility": False,
        "full_symbol_surface_pass": gaps["symbol_surface_pass"],
        "abi_subset_by_elf_symbol_name": public,
        "common_dynsym_coaddress_report": "coaddress.json",
        "dynamic_surface": "native standalone interpreter libc.so, not hosted libvelc.so",
        "hosted_primitive_symbols": len(Path("abi/musl/hosted.txt").read_text().split()),
        "binary_memory_assertions": int(binary.group(1)),
        "nextest_passed": int(summary.group(2)), "string_test_assertions_by_suite": strings,
        "targets": arch,
        "ledger": "proof-ledger.json",
        "upstream": "upstream.json",
        "sdk": {"report": "sdk.json", "headers": len(sdk["headers"]),
                "declarations": len(sdk["checked_declarations"]), "records": len(sdk["records"])},
        "application_checks": ["busybox-echo.json", "busybox-basic.json", "busybox-utilities.json", "busybox-field.json", "busybox-dynamic-basic.json", "busybox-dynamic-field.json", "rust-std.json", "zlib.json","lua.json","lua-cli.json","lua-stock.json"],
        "reproduction": ["make bootstrap", "make refs", "make check applications",
                         "make full-abi  # fails while names are missing"],
        "interpretation": [
            "Verus units are not counts of proven C functions. Whole-crate Verus scans only participating code.",
            "See README and verification scope for unverified FFI, machine, allocation, I/O and loader boundaries.",
            "ISA caps constrain allowable implementations; actual features are detected at runtime.",
            "Matching symbol metadata and passing finite behavioral tests do not imply full ABI or semantics.",
            "The historical benchmark directory identifies the exact artifacts measured, independently of this checkpoint."
        ],
        "blockers": [
            "Public symbol gaps and incomplete headers, semantics, calling conventions, symbol versions and types.",
            "Missing general dependency-graph loading, full TLS models, cancellation, full synchronization modes, complete signal handling, secure startup, libc subsystems and realistic workload coverage.",
            "Unchecked code and assumptions at the C, Rust, assembly, OS and compiler boundaries.",
            "Performance losses across multiple sizes and workloads, and insufficient hardware coverage."
        ]
    })


if __name__ == "__main__":
    record()
