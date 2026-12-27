//! Relocation of objects against the global scope.
use super::lookup::{Definition, Query, legacy64};
use super::machine;
use super::object::*;
use super::records::{Entry, Relocations};
use super::relr::packed;
use super::shelf::Shelf;
use super::state::*;
use super::stores::{COPY, GLOB_DAT, JUMP_SLOT, Left, RELATIVE, Relocation, addend, slot};
use super::tables::symbol;
use core::ffi::c_int;
use core::ptr;

#[cfg(target_arch = "aarch64")]
core::arch::global_asm!(include_str!("tlsdesc_aarch64.S"));
#[cfg(target_arch = "x86_64")]
core::arch::global_asm!(include_str!("tlsdesc_x86_64.S"));
unsafe extern "C" {
    fn __velc_tlsdesc_static();
    fn __velc_tlsdesc_dynamic();
    fn mprotect(at: usize, len: usize, prot: c_int) -> c_int;
}

fn resolver(f: unsafe extern "C" fn()) -> usize {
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
        // SAFETY: the file says that this is a relocation of the object.
        let addend = addend(kind, (*dso).base, &entry);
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
            if sym.own(cfg!(velc_protected_local)) {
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
        let (address, value) = if def.found() {
            (def.address(), (*def.sym).value)
        } else {
            (0, 0)
        };
        let (module, block) = if def.dso.is_null() {
            (0, 0)
        } else {
            ((*def.dso).tls_id, (*def.dso).tls.offset)
        };
        let relocation = Relocation {
            kind,
            base: (*dso).base,
            offset: entry.offset,
            addend,
            address,
            value,
            module,
            block,
            late: STATE.runtime && module > STATE.tls_startup,
            size,
        };
        if kind == COPY
            && let Some(n) = size
            && def.found()
            && !machine::copyable(def.dso, address, n)
        {
            stop!(
                c"Error relocating %s: %s: the definition is too short for a copy",
                (*dso).name,
                name
            );
            return Ok(());
        }
        // SAFETY: as above, and `table` and `retry_lazy` say when the place can be
        // written; a definition of a copied symbol has the size of the copy.
        match relocation.apply(resolver(__velc_tlsdesc_static)) {
            Left::Nothing => {}
            Left::Static => {
                stop!(
                    c"Error relocating %s: %s: initial-exec TLS resolves to dynamic definition in %s",
                    (*dso).name,
                    name,
                    (*def.dso).name
                );
            }
            Left::Descriptor => {
                let t = zeroed::<Descriptor>(1);
                if t.is_null() {
                    stop!(
                        c"Error relocating %s: cannot allocate TLSDESC for %s",
                        (*dso).name,
                        name
                    );
                    return Ok(());
                }
                t.write(Descriptor {
                    slot: slot(module, STATE.tls_startup),
                    id: module,
                    offset: relocation.in_block(),
                    next: (*dso).descriptors,
                });
                (*dso).descriptors = t;
                relocation.resolve_later(resolver(__velc_tlsdesc_dynamic), t.expose_provenance());
            }
            Left::Source => stop!(
                c"Error relocating %s: %s: the definition cannot be copied",
                (*dso).name,
                name
            ),
            Left::Unknown => stop!(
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

const READ: c_int = 1;
const WRITE: c_int = 2;

/// Give the part of an object that relocations fill this protection.
unsafe fn seal(p: *mut Dso, protection: c_int) -> Result<(), Stop> {
    unsafe {
        let (lo, hi) = (*p).relro;
        // As in musl, the message does not name the error of this call.
        let before = errno();
        let done = lo == hi
            || mprotect((*p).base.wrapping_add(lo), hi.wrapping_sub(lo), protection) == 0
            || errno() == 38;
        set_errno(before);
        if !done {
            stop!(
                c"Error relocating %s: RELRO protection failed: %m",
                (*p).name
            );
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
            if p != libc() && !machine::callable(p) {
                stop!(
                    c"Error relocating %s: a constructor or destructor is not code",
                    (*p).name
                );
            }
            seal(p, READ)?;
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
            // The object was sealed after its other relocations. musl dies here.
            let (lo, hi) = (*p).relro;
            let sealed = (0..count)
                .filter_map(|i| (*p).lazy.read(i))
                .any(|[at, _, _]| at < hi && at.saturating_add(8) > lo);
            if sealed {
                seal(p, READ | WRITE)?;
            }
            (*p).lazy.clear();
            let mut done = Ok(());
            for i in 0..count {
                // Still unresolved entries are stored again, never past `i`.
                let Some([offset, info, addend]) = (*p).lazy.read(i) else {
                    break;
                };
                done = apply(
                    p,
                    Entry {
                        offset,
                        info,
                        addend: Some(addend),
                    },
                );
                if done.is_err() {
                    break;
                }
            }
            if sealed {
                seal(p, READ)?;
            }
            done?;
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
