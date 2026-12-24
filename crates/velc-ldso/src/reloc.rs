//! Relocation of objects against the global scope.
use super::lookup::{Definition, Query, legacy64};
use super::object::*;
use super::state::*;
use core::ffi::c_int;
use core::ptr;

const COPY: u32 = 1024;
const GLOB_DAT: u32 = 1025;
const JUMP_SLOT: u32 = 1026;
const RELATIVE: u32 = 1027;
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

#[derive(Clone, Copy)]
struct Entry {
    offset: usize,
    info: usize,
    /// None when the addend is stored at the target, as in REL tables.
    addend: Option<usize>,
}

unsafe fn apply(dso: *mut Dso, entry: Entry) -> Result<(), Stop> {
    unsafe {
        let d = &mut *dso;
        let kind = entry.info as u32;
        let index = entry.info >> 32;
        // The interpreter relocated itself before anything else ran.
        if kind == 0 || kind == RELATIVE && dso == libc() {
            return Ok(());
        }
        let place = d.at::<usize>(entry.offset);
        let mut addend = match entry.addend {
            Some(a) => a,
            None if matches!(kind, GLOB_DAT | JUMP_SLOT | COPY) => 0,
            None if kind == TLSDESC => place.add(1).read_unaligned(),
            None => place.read_unaligned(),
        };
        let (mut def, mut name, mut sym) = (
            Definition {
                sym: ptr::null(),
                dso,
            },
            c"(local)".as_ptr(),
            ptr::null::<Sym>(),
        );
        if index != 0 {
            sym = d.syms.add(index);
            name = d.string((*sym).name as usize);
            if (*sym).bind() == STB_LOCAL {
                def.sym = sym;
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
                if !def.found() && ((*sym).shndx != 0 || (*sym).bind() != STB_WEAK) {
                    if !d.lazy.is_null() && matches!(kind, JUMP_SLOT | GLOB_DAT) {
                        d.lazy
                            .add(d.lazy_count)
                            .write([entry.offset, entry.info, addend]);
                        d.lazy_count += 1;
                        return Ok(());
                    }
                    stop!(c"Error relocating %s: %s: symbol not found", d.name, name);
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
            RELATIVE => place.write_unaligned(d.base.wrapping_add(addend)),
            COPY if !sym.is_null() => {
                let from = ptr::with_exposed_provenance::<u8>(value);
                ptr::copy_nonoverlapping(from, place.cast(), (*sym).size);
            }
            DTPMOD => place.write_unaligned(id),
            DTPREL => place.write_unaligned(tls.wrapping_add(addend)),
            TPREL if late => {
                stop!(
                    c"Error relocating %s: %s: initial-exec TLS resolves to dynamic definition in %s",
                    d.name,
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
                            d.name,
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
                        next: d.descriptors,
                    });
                    d.descriptors = t;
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
                d.name,
                kind as c_int
            ),
        }
    }
    Ok(())
}

unsafe fn table(dso: *mut Dso, vaddr: usize, bytes: usize, words: usize) -> Result<(), Stop> {
    unsafe {
        let mut at = (*dso).at::<usize>(vaddr).cast_const();
        let mut left = bytes;
        while left >= words * 8 {
            let entry = Entry {
                offset: at.read(),
                info: at.add(1).read(),
                addend: if words == 3 {
                    Some(at.add(2).read())
                } else {
                    None
                },
            };
            apply(dso, entry)?;
            at = at.add(words);
            left -= words * 8;
        }
    }
    Ok(())
}

/// Packed relative relocations. The interpreter must not contain any.
unsafe fn packed(d: &Dso, vaddr: usize, bytes: usize) {
    let mut at = d.at::<usize>(vaddr).cast_const();
    let mut place = ptr::null_mut::<usize>();
    let add = |p: *mut usize| unsafe { p.write(p.read().wrapping_add(d.base)) };
    for _ in 0..bytes / 8 {
        let word = unsafe { at.read() };
        if word & 1 == 0 {
            place = d.at(word);
            add(place);
            place = place.wrapping_add(1);
        } else {
            for i in 0..63 {
                if word >> (i + 1) & 1 != 0 {
                    add(place.wrapping_add(i));
                }
            }
            place = place.wrapping_add(63);
        }
        at = at.wrapping_add(1);
    }
}

pub(crate) unsafe fn one(dso: *mut Dso) -> Result<(), Stop> {
    unsafe {
        let t = (*dso).tags();
        let plt = if t.get(dt::PLTREL) == dt::RELA { 3 } else { 2 };
        table(dso, t.get(dt::JMPREL), t.get(dt::PLTRELSZ), plt)?;
        table(dso, t.get(dt::REL), t.get(dt::RELSZ), 2)?;
        table(dso, t.get(dt::RELA), t.get(dt::RELASZ), 3)?;
        if dso != libc() {
            packed(&*dso, t.get(dt::RELR), t.get(dt::RELRSZ));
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
        let t = (*p).tags();
        let flags = search((*p).dynv, dt::FLAGS_1).unwrap_or(0);
        if t.get(dt::BIND_NOW) != 0 || t.get(dt::FLAGS) & 8 != 0 || flags & 1 != 0 {
            return Ok(());
        }
        let count = t.get(dt::RELSZ) / 16 + t.get(dt::RELASZ) / 24 + t.get(dt::PLTRELSZ) / 16 + 1;
        let store = zeroed::<[usize; 3]>(count);
        if store.is_null() {
            stop!(c"Error preparing lazy relocation for %s: %m", (*p).name);
            return Ok(());
        }
        (*p).lazy = store;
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
            let count = (*p).lazy_count;
            (*p).lazy_count = 0;
            for i in 0..count {
                // Still unresolved entries are stored again, never past `i`.
                let [offset, info, addend] = (*p).lazy.add(i).read();
                apply(
                    p,
                    Entry {
                        offset,
                        info,
                        addend: Some(addend),
                    },
                )?;
            }
            if (*p).lazy_count != 0 {
                (*p).lazy_next = STATE.lazy_head;
                STATE.lazy_head = p;
            } else {
                release((*p).lazy);
                (*p).lazy = ptr::null_mut();
                (*p).lazy_next = ptr::null_mut();
            }
            p = next;
        }
    }
    Ok(())
}
