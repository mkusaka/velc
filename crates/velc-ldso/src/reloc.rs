//! Relocation of objects against the global scope.
use super::lookup::{Definition, Query, legacy64};
use super::object::*;
use super::records::{Entry, Relocations};
use super::relr::{RELATIVE, packed};
use super::shelf::Shelf;
use super::state::*;
use super::tables::symbol;
use core::ffi::c_int;
use core::ptr;

const COPY: u32 = 1024;
const GLOB_DAT: u32 = 1025;
const JUMP_SLOT: u32 = 1026;
const DTPMOD: u32 = 1028;
const DTPREL: u32 = 1029;
const TPREL: u32 = 1030;
const TLSDESC: u32 = 1031;
const ABS64: u32 = 257;

/// Slots of dynamic modules inside the thread record, relative to TP. This
/// mirrors `velc-rt/src/loaded.rs`; later modules always take the slow path.
const INLINE: usize = 32;
const FIRST_SLOT: usize = (2368_usize + 8).wrapping_sub(2640);

core::arch::global_asm!(include_str!("tlsdesc_aarch64.S"));
unsafe extern "C" {
    fn __velc_tlsdesc_static();
    fn __velc_tlsdesc_dynamic();
    fn mprotect(at: usize, len: usize, prot: c_int) -> c_int;
}

fn address(f: unsafe extern "C" fn()) -> usize {
    f as *const () as usize
}

/// The symbol may be found in `dso` itself, so there is no reference to the
/// whole object here.
unsafe fn apply(dso: *mut Dso, entry: Entry) -> Result<(), Stop> {
    unsafe {
        let kind = entry.info as u32;
        let index = entry.info >> 32;
        // The interpreter relocated itself before anything else ran.
        if kind == 0 || kind == RELATIVE && dso == libc() {
            return Ok(());
        }
        let place = pointer::<usize>((*dso).base, entry.offset);
        let mut addend = match entry.addend {
            Some(a) => a,
            None if matches!(kind, GLOB_DAT | JUMP_SLOT | COPY) => 0,
            None if kind == TLSDESC => place.add(1).read_unaligned(),
            None => place.read_unaligned(),
        };
        let (mut def, mut name, mut size) = (
            Definition {
                sym: ptr::null(),
                dso,
            },
            c"(local)".as_ptr(),
            None,
        );
        if index != 0 {
            let (at, sym, text) = symbol(&(*dso).tables, index);
            name = text;
            size = Some(sym.size);
            if sym.bind() == STB_LOCAL {
                def.sym = at;
            } else {
                let scope = if kind == COPY {
                    (*STATE.head).syms_next
                } else {
                    STATE.head
                };
                def = Query::new(name, kind == JUMP_SLOT).global(scope);
                if !def.found() {
                    def = legacy64(name, libc());
                }
                if !def.found() && (sym.shndx != 0 || sym.bind() != STB_WEAK) {
                    if matches!(kind, JUMP_SLOT | GLOB_DAT)
                        && (*dso).lazy.push([entry.offset, entry.info, addend])
                    {
                        return Ok(());
                    }
                    stop!(
                        c"Error relocating %s: %s: symbol not found",
                        (*dso).name,
                        name
                    );
                    return Ok(());
                }
            }
        }
        let (value, tls) = if def.found() {
            (def.address(), (*def.sym).value)
        } else {
            (0, 0)
        };
        let (id, tls_offset) = if def.dso.is_null() {
            (0, 0)
        } else {
            ((*def.dso).tls_id, (*def.dso).tls.offset)
        };
        let late = STATE.runtime && id > STATE.tls_startup;
        match kind {
            ABS64 | GLOB_DAT | JUMP_SLOT => place.write_unaligned(value.wrapping_add(addend)),
            RELATIVE => place.write_unaligned((*dso).base.wrapping_add(addend)),
            COPY if let Some(size) = size => {
                let from = ptr::with_exposed_provenance::<u8>(value);
                ptr::copy_nonoverlapping(from, place.cast(), size);
            }
            DTPMOD => place.write_unaligned(id),
            DTPREL => place.write_unaligned(tls.wrapping_add(addend)),
            TPREL if late => {
                stop!(
                    c"Error relocating %s: %s: initial-exec TLS resolves to dynamic definition in %s",
                    (*dso).name,
                    name,
                    (*def.dso).name
                );
            }
            TPREL => place.write_unaligned(tls.wrapping_add(tls_offset).wrapping_add(addend)),
            TLSDESC => {
                addend = addend.wrapping_add(tls);
                if late {
                    let t = zeroed::<Descriptor>(1);
                    if t.is_null() {
                        stop!(
                            c"Error relocating %s: cannot allocate TLSDESC for %s",
                            (*dso).name,
                            name
                        );
                        return Ok(());
                    }
                    let nth = id - STATE.tls_startup - 1;
                    let slot = if nth < INLINE {
                        FIRST_SLOT.wrapping_add(8 * nth)
                    } else {
                        0
                    };
                    t.write(Descriptor {
                        slot,
                        id,
                        offset: addend,
                        next: (*dso).descriptors,
                    });
                    (*dso).descriptors = t;
                    place.write_unaligned(address(__velc_tlsdesc_dynamic));
                    place.add(1).write_unaligned(t.expose_provenance());
                } else {
                    place.write_unaligned(address(__velc_tlsdesc_static));
                    place
                        .add(1)
                        .write_unaligned(tls_offset.wrapping_add(addend));
                }
            }
            _ => stop!(
                c"Error relocating %s: unsupported relocation type %d",
                (*dso).name,
                kind as c_int
            ),
        }
    }
    Ok(())
}

unsafe fn table(dso: *mut Dso, vaddr: usize, bytes: usize, addends: bool) -> Result<(), Stop> {
    unsafe {
        // SAFETY: the dynamic section says where the table is, and musl
        // relies on that as well.
        let mut entries = Relocations::new(pointer((*dso).base, vaddr), bytes, addends);
        while let Some(entry) = entries.next() {
            apply(dso, entry)?;
        }
    }
    Ok(())
}

pub(crate) unsafe fn one(dso: *mut Dso) -> Result<(), Stop> {
    unsafe {
        let t = Dso::tags(dso);
        let plt = t.get(dt::PLTREL) == dt::RELA;
        table(dso, t.get(dt::JMPREL), t.get(dt::PLTRELSZ), plt)?;
        table(dso, t.get(dt::REL), t.get(dt::RELSZ), false)?;
        table(dso, t.get(dt::RELA), t.get(dt::RELASZ), true)?;
        if dso != libc() {
            // Packed relative relocations. The interpreter has none.
            let base = (*dso).base;
            packed(base, pointer(base, t.get(dt::RELR)), t.get(dt::RELRSZ));
        }
    }
    Ok(())
}

/// Relocate every object from `first` on that still needs it.
pub(crate) unsafe fn all(first: *mut Dso) -> Result<(), Stop> {
    unsafe {
        for p in Chain(first) {
            if (*p).relocated {
                continue;
            }
            one(p)?;
            let (lo, hi) = (*p).relro;
            if lo != hi
                && mprotect((*p).base.wrapping_add(lo), hi.wrapping_sub(lo), 1) != 0
                && errno() != 38
            {
                stop!(
                    c"Error relocating %s: RELRO protection failed: %m",
                    (*p).name
                );
            }
            (*p).relocated = true;
        }
    }
    Ok(())
}

/// Let unresolved function and data imports wait for a later load.
pub(crate) unsafe fn prepare_lazy(p: *mut Dso) -> Result<(), Stop> {
    unsafe {
        let t = Dso::tags(p);
        let flags = search((*p).dynv, dt::FLAGS_1).unwrap_or(0);
        if t.get(dt::BIND_NOW) != 0 || t.get(dt::FLAGS) & 8 != 0 || flags & 1 != 0 {
            return Ok(());
        }
        let count = t.get(dt::RELSZ) / 16 + t.get(dt::RELASZ) / 24 + t.get(dt::PLTRELSZ) / 16 + 1;
        (*p).lazy = Shelf::fresh(count);
        if !(*p).lazy.made() {
            stop!(c"Error preparing lazy relocation for %s: %m", (*p).name);
            return Ok(());
        }
        (*p).lazy_next = STATE.lazy_head;
        STATE.lazy_head = p;
    }
    Ok(())
}

pub(crate) unsafe fn retry_lazy() -> Result<(), Stop> {
    unsafe {
        let mut p = STATE.lazy_head;
        STATE.lazy_head = ptr::null_mut();
        while !p.is_null() {
            let next = (*p).lazy_next;
            let count = (*p).lazy.len();
            (*p).lazy.clear();
            for i in 0..count {
                // Still unresolved entries are stored again, never past `i`.
                let Some([offset, info, addend]) = (*p).lazy.read(i) else {
                    break;
                };
                apply(
                    p,
                    Entry {
                        offset,
                        info,
                        addend: Some(addend),
                    },
                )?;
            }
            if (*p).lazy.len() != 0 {
                (*p).lazy_next = STATE.lazy_head;
                STATE.lazy_head = p;
            } else {
                release((*p).lazy.take());
                (*p).lazy_next = ptr::null_mut();
            }
            p = next;
        }
    }
    Ok(())
}
