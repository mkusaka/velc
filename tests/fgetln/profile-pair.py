"""Check the actually linked profiles, not just a declared build flag."""
import hashlib
import json
from pathlib import Path
from subprocess import check_output
import sys


def require(ok, detail):
    if not ok:
        raise SystemExit(detail)


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def inspect(stage, profile, policy):
    stage = Path(stage)
    receipt = json.loads((stage / "sdk-build-inputs.json").read_bytes())
    require(receipt["profile"] == profile and receipt["getdelim_policy"] == policy, "wrong policy")
    for name, digest in receipt["runtime"].items():
        require(sha(stage / name) == digest, "wrong shipped artifact: " + name)
    proof = json.loads((stage/"stdio-verification.json").read_bytes())
    result = proof["verification-results"]
    require(result["success"] and result["errors"] == 0 and result["is-verifying-entire-crate"], "unverified stdio")
    names = {k.rsplit("::",1)[-1] for k in proof["func-details"]}
    shared = {"delimiter_span", "line_growth", "line_admits", "fresh_equal"}
    own, other = ("signed_equal", "unsigned_equal") if policy=="musl-1.2.6" else ("unsigned_equal", "signed_equal")
    require(shared <= names and own in names and other not in names, "wrong compiled proof inventory")
    archive = stage / "libvelc.a"
    names = check_output(["ar", "t", archive], text=True).splitlines()
    require(len(set(names)) == len(names), "ambiguous archive member")
    members = {name: hashlib.sha256(check_output(["ar", "p", archive, name])).hexdigest() for name in names}
    attrs = set()
    for row in check_output(["readelf", "--dyn-syms", "--wide", stage / "libc.so"], text=True).splitlines():
        w = row.split()
        if len(w) == 8 and w[4] in ("GLOBAL", "WEAK") and w[6] != "UND":
            attrs.add((w[3], w[4], w[5], w[7], w[2] if w[3] in ("OBJECT", "TLS") else ""))
    require(len(attrs) > 1000 and members["stdio.o"] == sha(stage / "stdio-rustc.o"), "missing inventory or unmatched stdio proof object")
    return receipt, members, attrs


if __name__ == "__main__":
    a, b = sys.argv[1:]
    ra, ma, aa = inspect(a, "default", "posix-unsigned-byte")
    rb, mb, ab = inspect(b, "getdelim-musl126", "musl-1.2.6")
    require(ra["reviewed_build_inputs_sha256"] == rb["reviewed_build_inputs_sha256"], "different source manifest")
    require(ma.keys() == mb.keys() and {k for k in ma if ma[k] != mb[k]} == {"stdio.o"}, "unexpected archive member differences")
    require(aa == ab, "public ABI attributes differ")
    require({k for k in ra["runtime"] if ra["runtime"][k] != rb["runtime"][k]} == {"libc.so", "libvelc.a"}, "unexpected shipped runtime differences")
    print("PASS getdelim policy pair: identical source, CRTs, public ELF attributes and all archive members except verified stdio.o")
