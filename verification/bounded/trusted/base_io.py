"""Stage only the ISA or C boundary of five base I/O wrappers."""
from hashlib import sha256
import re

ROWS = {
    ("velc-base", "raw", "errno_pointer"): (
        "ensures own_errno(at),\n    opens_invariants none\n    no_unwind",
        "r == expected", "tc.wrapping_add(checks::ERRNO_OFFSET).cast()",
        "tc.wrapping_add(checks::ERRNO_OFFSET + 4).cast()"),
    ("velc-base", "raw", "set_errno"): (
        "", "data[i] == if i == 13 { error } else { before[i] }",
        "errno_pointer().write(error)", "errno_pointer().write(error ^ 1)"),
    ("velc-base", "errno", "place"): (
        "ensures r.1@.at() == r.0,", "r == expected",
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
TLS = 'asm!("mov {}, fs:[0]", out(reg) tc, options(nostack, readonly, preserves_flags));'
NATIVE = {
    ("gate", "raw"): "351ca0cab55ff5119ffee59a7a7675e0a779d397899390dc5ee52c231110b1c5",
    ("arch/mod", "thread_record"): "91fc94492ea0ca150217a3782cf2c5b62ca66c90c211b74c838c4b6784a1fe29",
}


def pinned_body(text, module, leaf, closed):
    match = re.search(rf"(?m)^pub unsafe fn {leaf}\([^\n]*\{{", text)
    if match:
        body = match[0][:-1] + closed(text, match.end() - 1)
        if sha256(body.encode()).hexdigest() == NATIVE[module, leaf]:
            return body
    raise SystemExit(f"base/{module}::{leaf}: assembly model needs review")


def prepare(root, row, wrong, source, closed, x86):
    _, module, _ = row
    tls = "crate::io_model::tp()" + (".wrapping_add(4)" if wrong else "")
    if module == "raw" and x86:
        path = source(root, "velc-base", "raw")
        text = path.read_text()
        if text.count(TLS) != 1:
            raise SystemExit("base/raw::errno_pointer: register-read model needs review")
        path.write_text(text.replace(TLS, f"{{ tc = {tls}; }}"))
    elif module in ("raw", "plain"):
        part, leaf, value = ("arch/mod", "thread_record", tls) if module == "raw" else (
            "gate", "raw", "crate::io_model::syscall(" + ("n ^ 1" if wrong else "n") + ", a)")
        path = source(root, "velc-base", part)
        text = path.read_text()
        original = pinned_body(text, part, leaf, closed)
        path.write_text(text.replace(original, original.partition("{")[0] + "{ " + value + " }"))
    elif wrong:
        path = root / "verification/bounded/trusted/base_errno.rs"
        text = path.read_text()
        old = "(&raw mut SLOTS).cast()"
        if text.count(old) != 1:
            raise SystemExit("base/errno::place: wrong local-slot model needs review")
        path.write_text(text.replace(old, "(&raw mut SLOTS).cast::<i32>().wrapping_add(1)"))
