"""Check bulk-conversion contracts with the verifier's mutant runner."""
import platform
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "verification"))
import mutants

if __name__ == "__main__":
    mutants.ROWS = [
        ("mb", "lib.rs", "target", "if d.addr()==0 {0} else {n}", "if d.addr()==0 {0} else {n.saturating_sub(1)}"),
    ]
    if platform.machine() == "x86_64":
        mutants.ROWS += [
            ("mb", "lib.rs", "run_bytes", "if c==0 {break;}", "if c==0 && i!=0 {break;}"),
            ("mb", "lib.rs", "ascii4", "if d==0||d>=128", "if d==0"),
            ("mb", "lib.rs", "ascii4", "to.set(at+1,b as i32);", "to.set(at+1,a as i32);"),
        ]
    sys.exit(mutants.main())
