"""Check the native ABI frame across the x86 memory detector and XGETBV leaf."""
# These encodings change only caller-saved values or flags. The frame proof
# deliberately forgets their values and takes both successors of every branch.
SCRATCH = tuple(bytes.fromhex(w) for w in '''31f6 31c0 31c9 83f807 b801000000
    f7d1 f7c10000001c 4889c7 4189f9 41f7d1 b807000000 41f6c106 0f95c0
    41f6c020 0f94c1 08c1 f7d7 81e7e6000000 41f7d0 4181e000000140 4109f8
    400f94c6 40fec6 40f6c706 0f94c0 83e620 c1ee05 4020c6 89f0'''.split())
SAVE = {bytes.fromhex(w): reg for w, reg in (('4889df', 7), ('4989d8', 8), ('4889de', 6))}
SWAP = {bytes.fromhex(w): reg for w, reg in (('4887fb', 7), ('4c87c3', 8), ('4887f3', 6))}
ABI = 'memory detector does not restore RBX and its native return frame'


def detector(code, call, store):
    # First decode the full body so a branch cannot land in an instruction.
    insns = {}
    pc = 0
    while pc < len(code):
        tail = code[pc:]
        if match := next((w for w in SCRATCH if tail.startswith(w)), None):
            size, op, arg = len(match), 'scratch', None
        elif match := next((w for w in SAVE if tail.startswith(w)), None):
            size, op, arg = 3, 'save', SAVE[match]
        elif match := next((w for w in SWAP if tail.startswith(w)), None):
            size, op, arg = 3, 'swap', SWAP[match]
        elif tail.startswith(b'\x0f\xa2'):
            size, op, arg = 2, 'cpuid', None
        elif tail[0] in (0x72, 0x75) and len(tail) >= 2:
            size, op, arg = 2, 'branch', pc+2+int.from_bytes(tail[1:2], 'little', signed=True)
        elif tail[0] == 0x50:
            size, op, arg = 1, 'push', None
        elif tail.startswith(bytes.fromhex('488d642408')) or tail.startswith(bytes.fromhex('4883c408')):
            size, op, arg = (5 if tail[1] == 0x8d else 4), 'pop', None
        elif pc == call-1 and tail.startswith(b'\xe8\0\0\0\0'):
            size, op, arg = 5, 'call', None
        elif pc == store-3 and tail.startswith(b'\x40\x88\x35\0\0\0\0'):
            size, op, arg = 7, 'store', None
        elif tail[0] == 0xc3:
            size, op, arg = 1, 'ret', None
        else:
            raise ValueError(f'unreviewed memory detector instruction at +{pc:#x}')
        insns[pc] = pc+size, op, arg
        pc += size
    if insns.get(call-1, (None, None))[1] != 'call' or insns.get(store-3, (None, None))[1] != 'store':
        raise ValueError('detector relocation is not in the decoded call or cache store')
    for pc, (_, op, arg) in insns.items():
        if op == 'branch' and (arg <= pc or arg not in insns):
            raise ValueError('memory detector branch is not forward to a decoded instruction')

    # Track all possible homes of incoming RBX, and the private stack word.
    todo, seen = [(0, frozenset({3}), 0)], set()
    while todo:
        pc, saved, depth = todo.pop()
        if pc not in insns:
            raise ValueError('memory detector escapes its decoded span')
        seen.add(pc)
        end, op, arg = insns[pc]
        if op == 'ret':
            if 3 not in saved or depth != 0:
                raise ValueError(ABI)
            continue
        if op in ('scratch', 'call'):
            saved &= {3}
        if op == 'save':
            saved = saved - {arg} | ({arg} if 3 in saved else set())
        if op == 'swap':
            saved = saved ^ ({3, arg} if (3 in saved) != (arg in saved) else set())
        if op == 'cpuid':
            saved -= {3}
        if op == 'branch':
            todo.append((arg, saved, depth))
        if op == 'call' and depth != 1:
            raise ValueError(ABI)
        depth += (op == 'push') - (op == 'pop')
        if not 0 <= depth <= 1:
            raise ValueError(ABI)
        todo.append((end, saved, depth))
    if seen != insns.keys():
        raise ValueError('unreachable bytes in memory detector frame check')


def xgetbv(code):
    # XOR ECX,ECX; XGETBV; shift the high word and join it with the low word;
    # RET. Both XGETBV outputs and the register operations are caller-saved.
    if code != bytes.fromhex('31c90f01d048c1e2204809d0c3'):
        raise ValueError(f'unreviewed XGETBV frame: {code.hex()}')


def call_and_store(code):
    # Only these two reviewed detector layouts carry relocations. Their actual
    # sources and targets are checked by memory_x86_elf before canonicalizing.
    if len(code) == 0x89:
        return 0x2e, 0x82
    if len(code) == 0x64:
        return 0x2e, 0x5d
    raise ValueError('unreviewed memory detector layout')


def clobber_control(code, call, store):
    # Replace the first 3-byte RBX restore with a same-size scratch move. It
    # still reaches every decoded return but leaves CPUID's EBX in place.
    at = code.index(bytes.fromhex('4887fb'))
    wrong = code[:at]+bytes.fromhex('4889c7')+code[at+3:]
    try:
        detector(wrong, call, store)
    except ValueError as error:
        if str(error) != ABI:
            raise
    else:
        raise ValueError('memory detector accepted the planted RBX clobber')
