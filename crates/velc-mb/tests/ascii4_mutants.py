"""Check the x86-64 four-byte widening contract with the verifier's mutant runner."""
import platform
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "verification"))
import mutants

if __name__ == "__main__":
    if platform.machine() != "x86_64":
        sys.exit("the four-byte widening path is for x86-64")
    mutants.ROWS = [
        ("mb", "lib.rs", "ascii4", "if d==0||d>=128", "if d==0"),
        ("mb", "lib.rs", "ascii4", "to.set(at+1,b as i32);", "to.set(at+1,a as i32);"),
    ]
    sys.exit(mutants.main())
