"""Replace only the allocator's pinned instruction sites in staged fixtures."""
from hashlib import sha256
import re

ROWS = {
    ("velc-alloc", "memory", "map"): (
        "requires len > 0,\n    ensures r matches Ok(m) ==> m.1@.whole(m.0, len as int) && m.1@.zero(),",
        "seen.0 == 1 && seen.1 == 9 && seen.2[j] == args[j] "
        "&& match r { Ok((at, _)) => error == 0 && at == base, Err(code) => error != 0 && code == error }",
        "Err(ret.wrapping_neg() as c_int)", "Err(ret.wrapping_neg() as c_int ^ 1)"),
    ("velc-alloc", "memory", "unmap"): (
        "requires _mapping.whole(base, len as int),", "seen.0 == 1 && seen.1 == 11 && seen.2[j] == args[j]",
        "// SAFETY: exactly one mapping, of which nobody else has the right to a byte.",
        "let len = len + 1;"),
    ("velc-alloc", "block", "remap"): (
        "requires\n        block.valid(), block.origin is Own, block.header().base == base, block.header().mapped_len == old,\n"
        "        new > old, new % 4096 == 0,\n    ensures\n"
        "        r matches Err(b) ==> b@ == block,\n"
        "        r matches Ok(m) ==> m.1@.whole(m.0, new as int)\n"
        "            && forall|i: int| 0 <= i < block.capacity() ==>\n"
        "                m.1@.bytes.byte(m.0@.addr + (block.start() - base@.addr) + i) == #[trigger] block.byte(i),",
        "seen.0 == 1 && seen.1 == 25 && seen.2[j] == args[j] "
        "&& match r { Ok((at, _)) => error == 0 && at == expected, Err(_) => error != 0 }",
        "ptr::with_exposed_provenance_mut(ret)", "ptr::with_exposed_provenance_mut(ret + 1)"),
    ("velc-alloc", "pool", "task"): ("", "r == expected", "\n    tid\n", "\n    tid ^ 1\n"),
    ("velc-alloc", "pool", "new"): (
        "ensures r.serves(_capacity),", "hint == 0 && bank.is_null()",
        "AtomicUsize::new(0)", "AtomicUsize::new(1)"),
}

# x86 unmap/remap leave some argument registers unspecified. Compare only
# the operands named by each call, not the padded tail of the model array.
SITES = {
    "map": ("bcfe35d7f90ca98ac9fc9d52158aa9e5dbae872f0419fc2aaf2fe42dc68b63e0",
            "result = crate::alloc_model::syscall(9, 0, len, 3, 0x22, usize::MAX, 0);", "crate::arch::syscall("),
    "unmap": ("4616f2585be8be906e68fc85bd3ca1f4334e4a42a7a57bb9c8480d21ad1dedb4",
              "let _ = crate::alloc_model::syscall(11, base.addr(), len, 0, 0, 0, 0);", "crate::arch::syscall("),
    "remap": ("8897bd91768dfa7a47860d683ea46d40c5eb9a4f9aad9d8cdc83c43d03f72588",
              "ret = crate::alloc_model::syscall(25, base.addr(), old, new, 1, 0, 0);", "crate::arch::syscall("),
    "task": ("e8a7936bd6a66d9e2308dfbb61c1f6c24fcfad896572f90ad8e96eb192d8f813",
             "tid = crate::alloc_model::tp().add(48).cast::<u32>().read_volatile();", "crate::arch::thread_record()"),
}


def stage(body, leaf, wrong=False):
    digest, x86, arm = SITES[leaf]
    asm = re.findall(r"(?s)core::arch::asm!\(.*?\);", body)
    if len(asm) != 1 or sha256(asm[0].encode()).hexdigest() != digest or body.count(arm) != 1:
        raise SystemExit(f"allocator {leaf}: instruction model needs review")
    replacement = "crate::alloc_model::tp()" if leaf == "task" else "crate::alloc_model::syscall("
    if wrong:
        if leaf == "task":
            shifted = replacement + ".wrapping_add(4)"
            x86, replacement = x86.replace(replacement, shifted), shifted
        else:
            x86 = x86.replace("::syscall(", "::wrong_syscall(")
            replacement = replacement.replace("::syscall(", "::wrong_syscall(")
    return body.replace(asm[0], "{ " + x86 + " }").replace(arm, replacement)
