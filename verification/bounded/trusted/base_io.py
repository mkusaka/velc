"""Stage only the ISA or C boundary of five base I/O wrappers."""
from hashlib import sha256
import re

# This effect harness executes a proved projection and models only its trusted TLS input.
PROJECTIONS = {
    ("velc-base", "raw", "errno_pointer"): (
        "ensures errno_field(at),\n    opens_invariants none\n    no_unwind",
        "r == expected", "tc.addr() + checks::ERRNO_OFFSET",
        "tc.addr() + (checks::ERRNO_OFFSET - 4)"),
}
ROWS = {
    **PROJECTIONS,
    ("velc-base", "raw", "set_errno"): (
        "", "data[i] == if i == 13 { error } else { before[i] }",
        "errno_pointer().write(error)", "errno_pointer().write(error ^ 1)"),
    ("velc-base", "errno", "place"): (
        "ensures r.1@.at() == r.0,\n    opens_invariants none", "r == expected",
        "(__errno_location(), Tracked::assume_new())",
        "(__errno_location().wrapping_add(1), Tracked::assume_new())"),
    ("velc-base", "plain", "open_call"): (
        "requires terminated(path), call.nr == 2,",
        "r == reply && seen.0 == 1 && seen.1 == 2 && seen.2[j] == args[j] && data[i] == before[i]",
        "syscall3(call.nr, path as usize, call.b, call.c)",
        "syscall3(call.nr, path as usize, call.c, call.b)"),
    ("velc-base", "plain", "close_on_exec"): (
        "", "seen == (1, 72, [fd, 2, 1, 0, 0, 0])",
        "syscall3(72, fd, 2, 1)", "syscall3(72, fd, 2, 0)"),
}
EFFECTS = {("velc-base", "raw", "errno_pointer"), ("velc-base", "errno", "place")}
MODEL_CONTROLS = EFFECTS | {("velc-base", "plain", "open_call")}
TLS = {
    ("raw", "current_tp"): 'asm!("mov {}, fs:[0]",out(reg) tp,options(nostack,readonly,preserves_flags));',
    ("arch/mod", "native_tp"): ('core::arch::asm!("mrs {}, tpidr_el0", out(reg) tp,\n'
                                 '            options(nostack, nomem, preserves_flags));'),
}
NATIVE = {
    ("gate", "raw"): "351ca0cab55ff5119ffee59a7a7675e0a779d397899390dc5ee52c231110b1c5",
    ("raw", "current_tp"): "3cfd6f09846593bb5adb54c1378c162e036a82af0650b3761aea08509c8baa8e",
    ("arch/mod", "native_tp"): "8e63a52f08fbfd2e41e26bab5d4016d225cdbec9c7491cf1b0203c28582f42b5",
}


def pinned_body(text, module, leaf, closed):
    op = TLS.get((module, leaf))
    if op:
        header = (r"(?m)^#\[verifier::external_body\]\n(?:#\[[^\n]+\]\n)*"
                  rf"(?:pub )?(?:unsafe )?fn {leaf}\([^\n]*\n(?:    [^\n]+\n)*\{{")
    else:
        header = rf"(?m)^pub unsafe fn {leaf}\([^\n]*\{{"
    matches = list(re.finditer(header, text))
    if len(matches) == 1:
        match, = matches
        body = match[0][:-1] + closed(text, match.end() - 1)
        if sha256(body.encode()).hexdigest() == NATIVE[module, leaf] and (not op or body.count(op) == 1):
            return body
    raise SystemExit(f"base/{module}::{leaf}: assembly model needs review")


def prepare(root, row, wrong, source, closed, x86):
    _, module, _ = row
    if module == "raw":
        part, leaf = ("raw", "current_tp") if x86 else ("arch/mod", "native_tp")
        path = source(root, "velc-base", part)
        text = path.read_text()
        original = pinned_body(text, part, leaf, closed)
        # The synthetic TPIDR_EL0 points just beyond the record, independently of the production offset.
        register = "crate::io_model::tp()" + ("" if x86 else ".wrapping_add(2640)")
        if wrong:
            register += ".wrapping_add(4)"
        path.write_text(text.replace(original, original.replace(TLS[part, leaf], f"tp = {register};"), 1))
    elif module == "plain":
        path = source(root, "velc-base", "gate")
        text = path.read_text()
        original = pinned_body(text, "gate", "raw", closed)
        nr = "n ^ 1" if wrong else "n"
        path.write_text(text.replace(original, original.partition("{")[0] + f"{{ crate::io_model::syscall({nr}, a) }}"))
    elif wrong:
        path = root / "verification/bounded/trusted/base_errno.rs"
        text = path.read_text()
        old = "(&raw mut SLOTS).cast()"
        if text.count(old) != 1:
            raise SystemExit("base/errno::place: wrong local-slot model needs review")
        path.write_text(text.replace(old, "(&raw mut SLOTS).cast::<i32>().wrapping_add(1)"))
