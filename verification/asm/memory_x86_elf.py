"""Public ELF entries and dispatch references for x86-64 memory functions."""
import hashlib
import struct

from elf import (HEADER, MACHINE, SECTION, SEGMENT, SYMBOL, defined_export, extra_index_entry,
                 function, members, relocation_overlaps, require_index)
from archive_check import Elf

X86 = MACHINE['x86_64']
CACHE, DETECT = range(2)
TARGETS = ((2, '__velc_velc_section_324', b'6memory3raw5LEVEL.0'),
           (4, '__velc_velc_section_17', b'6memory6detect'))


def archive(image, symbol, fields):
    files, index = members(image)
    relevant = [symbol.encode()+b'\0', *(alias.encode()+b'\0' for _, alias, _ in TARGETS if fields)]
    objects = [Elf(blob, label) for label, blob in files if any(name in blob for name in relevant)]
    (obj, sym), = [(obj, s) for obj in objects for s in obj.symbols if s.name == symbol and s.shndx]
    if obj.machine != X86 or sym.type != 2 or sym.bind not in (1, 2) or sym.visibility not in (0, 3):
        raise ValueError(f'not a public x86-64 {symbol} definition')

    def indexed(name, owner):
        if sum(member == owner for member, _ in files) != 1:
            raise ValueError(f'duplicate defining archive member for {name}')
        require_index(index, name, owner)

    indexed(symbol, obj.label)
    sec = obj.sections[sym.shndx]
    end = sym.value + sym.size
    if sec.type != 1 or sec.flags & 6 != 6 or not 0 <= sym.value < end <= len(sec.data):
        raise ValueError(f'{symbol} not in executable archive bytes')
    fixes = sorted((at-sym.value, kind, obj.symbols[n], add) for at,n,kind,add in obj.relocations[sym.shndx]
                   if relocation_overlaps(obj.machine, sym.value, end, at, kind))
    if len(fixes) != len(fields):
        raise ValueError(f'wrong {symbol} dispatch relocation count')
    for (at, kind, ref, add), (off, which) in zip(fixes, fields, strict=True):
        expected, alias, suffix = TARGETS[which]
        if (at, kind, ref.name, add, ref.bind, ref.shndx, ref.visibility) != (off, expected, alias, -4, 1, 0, 2):
            raise ValueError(f'wrong {symbol} dispatch relocation at +{off:#x}')
        (owner, target), = [(obj, s) for obj in objects for s in obj.symbols if s.name == alias and s.shndx]
        indexed(alias, owner.label)
        named, = [s for s in owner.symbols if s.shndx and s.name.encode().endswith(suffix)]
        dest = owner.sections[named.shndx]
        if (owner.machine != X86 or target.bind != 1 or target.visibility != 2 or named.bind != 0
                or (target.shndx, target.value) != (named.shndx, named.value)
                or dest.type != 1 or not 0 <= named.value < named.value + named.size <= len(dest.data)):
            raise ValueError(f'{symbol} archive relocation does not select the named dispatch target')
        if which == CACHE:
            if dest.flags & 7 != 3 or named.type != 1 or named.size != 1 or dest.data[named.value] != 255:
                raise ValueError(f'{symbol} cache is not an initialized writable byte')
        elif named.type != 2 or dest.flags & 6 != 6:
            raise ValueError(f'{symbol} detection helper is not executable')
    return sec.data[sym.value:end]


def linked_targets(image):
    _, _, _, _, _, phoff, shoff, _, _, phsize, phnum, shsize, shnum, _ = struct.unpack_from(HEADER, image)
    if phsize != 56 or shsize != 64:
        raise ValueError('wrong memory-function ELF header strides')
    sections = list(struct.iter_unpack(SECTION, image[shoff:shoff+shsize*shnum]))
    segments = list(struct.iter_unpack(SEGMENT, image[phoff:phoff+phsize*phnum]))
    symtab, = [h for h in sections if h[1] == 2]
    strings = sections[symtab[6]]
    pool = image[strings[4]:strings[4]+strings[5]]
    entries = [(pool[n:pool.index(0,n)], info, sh, va, size)
               for n,info,_,sh,va,size in struct.iter_unpack(SYMBOL, image[symtab[4]:symtab[4]+symtab[5]]) if sh]
    (_, info, sh, va, size), = [r for r in entries if r[0].endswith(TARGETS[CACHE][2])]
    _, typ, flags, base, offset, length, *_ = sections[sh]
    pos = offset + va - base
    loads = [row for row in segments if row[0] == 1 and row[3] <= va < row[3]+row[6]]
    if (info != 1 or typ != 1 or flags & 7 != 3 or size != 1 or not base <= va < base+length
            or len(loads) != 1 or not loads[0][1] & 2 or va >= loads[0][3]+loads[0][5]
            or pos != loads[0][2]+va-loads[0][3] or image[pos:pos+1] != b'\xff'):
        raise ValueError('linked cache is not an initialized writable byte')
    (detect, info, *_), = [r for r in entries if r[0].endswith(TARGETS[DETECT][2])]
    if info != 2:
        raise ValueError('linked detection helper is not local')
    (_, _, call, _), = function(image, X86, detect)
    return va, call


def canonical(code, pc, targets, fields):
    clean = bytearray(code)
    for off, which in fields:
        disp, = struct.unpack_from('<i', code, off)
        if pc+off+4+disp != targets[which]:
            raise ValueError(f'linked displacement at +{off:#x} reaches the wrong target')
        clean[off:off+4] = b'\0'*4
    return bytes(clean)


def linked(image, symbol, fields):
    name = symbol.encode()
    (_, code, va, _), = function(image, X86, name, public=True)
    if defined_export(image, name)[:2] != (va,len(code)):
        raise ValueError(f'dynamic {symbol} export does not point to checked function span')
    targets = linked_targets(image) if fields else ()
    return canonical(code, va, targets, fields), va, targets


def pin(code, symbol, expected):
    if (len(code), hashlib.sha256(code).hexdigest()) != expected:
        raise ValueError(f'{symbol} canonical byte hash changed')


def refuse(run, reason):
    try:
        run()
    except ValueError as e:
        if str(e) != reason:
            raise
    else:
        raise ValueError(f'wrong {reason} accepted')


def xor_byte(code, at, delta):
    return code[:at] + bytes([code[at]^delta]) + code[at+1:]


def checked_bytes(path, symbol, expected, fields, controls):
    image = path.read_bytes()
    if path.suffix == '.a':
        code = archive(image, symbol, fields)
        if controls:
            wrong = extra_index_entry(image, symbol)
            refuse(lambda: archive(wrong, symbol, fields),
                   f'archive index does not name only {symbol} in its defining member')
    else:
        code, pc, targets = linked(image, symbol, fields)
        if controls:
            name = symbol.encode()
            addr, _, pos = defined_export(image, name)
            wrong = image[:pos+8] + struct.pack('<Q',addr+1) + image[pos+16:]
            refuse(lambda: linked(wrong, symbol, fields), f'dynamic {symbol} export does not point to checked function span')
            raw = function(image,X86,name)[0][1]
            for off,_ in fields:
                refuse(lambda: canonical(xor_byte(raw,off,1),pc,targets,fields),
                       f'linked displacement at +{off:#x} reaches the wrong target')
    pin(code, symbol, expected)
    print(f'{path.parent.name}/{path.name}: public {symbol} SHA-256 {expected[1]} (canonical)')
    return code
