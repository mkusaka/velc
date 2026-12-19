#!/usr/bin/env python3
"""Synthetic controls for the SDK classification, never provider evidence."""
from pathlib import Path
from tempfile import TemporaryDirectory

from abi import S92_DECLARED, S92_ELF_ONLY, declarations, s92_no_declarations, s92_sdk_scope


def rejected(call, exact_fragment):
    try:
        call()
    except ValueError as err:
        if exact_fragment not in str(err):
            raise
    else:
        raise ValueError("synthetic negative was accepted: " + exact_fragment)


def main():
    names = S92_DECLARED | S92_ELF_ONLY
    s92_sdk_scope(names, S92_ELF_ONLY)
    rejected(lambda: s92_sdk_scope(names - {"prctl"}, S92_ELF_ONLY), "missing required S92 archive inventory: prctl")
    rejected(lambda: s92_sdk_scope(names, S92_ELF_ONLY | {"prctl"}), "required S92 declaration misclassified as ELF-only: prctl")
    with TemporaryDirectory(prefix="sdk-scope-negative-") as tmp:
        fixture = Path(tmp)
        ref, candidate = fixture / "reference", fixture / "candidate"
        for p in (ref, candidate):
            (p / "sys").mkdir(parents=True)
        imports = "#include <sys/prctl.h>\n"
        private_macros = "#define __NR_arch_prctl 158\n#define SYS_arch_prctl __NR_arch_prctl\n"
        ordinary = "int prctl(int, ...);\nint personality(unsigned long);\nint adjtimex(void *);\nint clock_adjtime(int, void *);\n"
        control = "void *malloc(__SIZE_TYPE__);\n"
        clean = private_macros + ordinary + control
        for p in (ref, candidate):
            (p / "sys/prctl.h").write_text(clean)
            s92_no_declarations(p, imports, "synthetic")
        checked = declarations(candidate, ref, imports, S92_DECLARED)
        if set(checked) != S92_DECLARED:
            raise ValueError("ordinary declarations unexpectedly excluded")
        for p in (ref, candidate):
            header = p / "sys/prctl.h"
            for name in sorted(S92_ELF_ONLY):
                header.write_text(clean + f"int {name}(void);\n")
                rejected(lambda: s92_no_declarations(p, imports, "synthetic"), f"forbidden SDK declaration {name}")
            header.write_text(clean)
        drop = "int prctl(int, ...);\n"
        assert clean.count(drop) == 1
        (candidate / "sys/prctl.h").write_text(clean.replace(drop, ""))
        rejected(lambda: declarations(candidate, ref, imports, S92_DECLARED), "missing candidate declarations ['prctl']")
        (candidate / "sys/prctl.h").write_text(clean)
        (ref / "sys/prctl.h").write_text(clean.replace(drop, ""))
        rejected(lambda: declarations(candidate, ref, imports, S92_DECLARED), "'prctl' undeclared")
    print("PASS synthetic S92 classification: syscall macros allowed; five declaration leaks and both missing-prctl controls rejected")


if __name__ == "__main__":
    main()
