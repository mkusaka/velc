#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
use core::{
    ffi::{CStr, c_char, c_void},
    ptr::null_mut,
    sync::atomic::{AtomicI32, AtomicPtr, Ordering},
};
use velc_lock::{pocket::Ticket, sleeping::Guard};
#[cfg(verus_keep_ghost)]
use velc_text::domain::domain_valid;
use velc_text::domain::{DomainContents, DomainGate};
use vstd::prelude::*;
unsafe extern "C" {
    // The shared symbol is the lock word; its storage slot is proof-only.
    static __velc_gettext_lock: AtomicI32;
    fn malloc(n: usize) -> *mut c_void;
    fn __errno_location() -> *mut i32;
    fn dgettext(domain: *const c_char, key: *const c_char) -> *mut c_char;
    fn dngettext(
        domain: *const c_char,
        key: *const c_char,
        plural: *const c_char,
        n: u64,
    ) -> *mut c_char;
}
static DOMAIN: AtomicPtr<c_char> = AtomicPtr::new(null_mut());
verus! {
fn choose_domain<T:Copy>(published:Option<T>,fallback:T)->(r:T)
    ensures r==match published {Some(p)=>p,None=>fallback},
{match published {Some(p)=>p,None=>fallback}}
fn domain_count(len:usize)->(r:Option<usize>)
    ensures r.is_some()==(len<=255),
        r.is_some() ==> r.unwrap()==len as int+1 && r.unwrap()<=256,
{if len<=255 {Some(len+1)} else {None}}

#[inline(always)]
uninterp spec fn default_domain_ticket() -> vstd::resource::Loc;

// The catalog unit exports `DomainGate` at this symbol; its only nonzero
// field is the original word. Its pocket starts with the null publication.
#[verifier::external_body]
#[inline(always)]
fn registered_domain() -> (r: &'static DomainGate)
    ensures r.domain_ticket_name() == default_domain_ticket(),
{
    unsafe { &*core::ptr::from_ref(&__velc_gettext_lock).cast::<DomainGate>() }
}

#[verifier::external_body]
#[inline(always)]
fn published() -> *mut c_char { DOMAIN.load(Ordering::Acquire) }

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn __gettextdomain() -> *mut c_char {
    let p = published();
    choose_domain(
        if p.addr() == 0 { None } else { Some(p) },
        messages(),
    )
}

#[verifier::external_body]
#[inline(always)]
fn messages() -> *mut c_char { c"messages".as_ptr().cast_mut() }

/// The typed ticket has the last publication of this location. Write-read
/// coherence permits a relaxed reload after the acquire of that ticket.
#[verifier::external_body]
#[inline(always)]
fn current(Tracked(ticket): Tracked<&Ticket<DomainContents>>) -> (p: *mut c_char)
    requires ticket.ticket_name() == default_domain_ticket(),
    ensures match ticket.stored_right().pointer {
        Some(published) => (p@.addr, p@.provenance) == published,
        None => p@.addr == 0,
    },
{
    DOMAIN.load(Ordering::Relaxed)
}

#[allow(dead_code)]
tracked struct SourceSpan {
    ghost pointer: *const c_char,
    ghost bytes: Seq<u8>,
}

/// # Safety
/// `name` points to a readable, terminated C string that stays readable and
/// unchanged until the copy consumes the span or the caller discards it.
#[verifier::external_body]
#[inline(always)]
unsafe fn source(name: *const c_char) -> (r: (*const c_char, usize, Tracked<SourceSpan>))
    requires name@.addr != 0,
    ensures r.0@ == name@, r.2@.pointer@ == name@, r.2@.bytes.len() == r.1 + 1, r.2@.bytes.last() == 0,
{
    let s = unsafe { CStr::from_ptr(name) };
    (s.as_ptr(), s.to_bytes().len(), Tracked::assume_new())
}

#[allow(dead_code)]
tracked struct DomainBlock { ghost pointer: *mut c_char }

#[verifier::external_body]
#[inline(always)]
fn allocate() -> (r: (*mut c_char, Tracked<Option<DomainBlock>>))
    ensures r.1@ is Some <==> r.0@.addr != 0,
        r.1@ matches Some(b) ==> b.pointer@ == r.0@,
{
    (unsafe { malloc(256) }.cast::<c_char>(), Tracked::assume_new())
}

#[verifier::external_body]
#[inline(always)]
fn long_name() {
    unsafe { __errno_location().write(22) }
}

/// The raw copy may overlap its source. The span describes the bytes before
/// the copy, including the terminator. Only the fresh block or the ticket's
/// published pointer, with its original provenance, authorizes the destination.
#[verifier::external_body]
#[inline(always)]
unsafe fn install(src: *const c_char, dest: *mut c_char, n: usize, fresh: bool,
    Tracked(span): Tracked<SourceSpan>, Tracked(block): Tracked<Option<DomainBlock>>,
    Tracked(ticket): Tracked<Ticket<DomainContents>>) -> (r: Tracked<Ticket<DomainContents>>)
    requires ticket.ticket_name() == default_domain_ticket(),
        0 < n <= 256, span.pointer@ == src@, span.bytes.len() == n, span.bytes.last() == 0, dest@.addr != 0,
        fresh == ticket.stored_right().pointer.is_none(),
        fresh ==> (block matches Some(b) && b.pointer@ == dest@),
        !fresh ==> ticket.stored_right().pointer == Some((dest@.addr, dest@.provenance)),
    ensures r@.ticket_name() == ticket.ticket_name(), r@.stored_right().pointer == Some((dest@.addr, dest@.provenance)),
        r@.stored_right().bytes == span.bytes,
{
    unsafe { core::ptr::copy(src, dest, n) };
    if fresh {
        DOMAIN.store(dest, Ordering::Release);
    }
    Tracked::assume_new()
}

#[inline(always)]
fn put_back(gate: &DomainGate, guard: &mut Guard<'_>, Tracked(ticket): Tracked<Ticket<DomainContents>>)
    requires old(guard).guard_word() == gate.domain_word(), old(guard).guard_key().opens(gate.domain_word()),
        !old(guard).guard_key().slot_ready(), ticket.ticket_name() == gate.domain_ticket_name(), domain_valid(ticket.stored_right()),
    ensures final(guard).guard_word() == gate.domain_word(), final(guard).guard_key().opens(gate.domain_word()),
        final(guard).guard_key().slot_ready(),
{
    // SAFETY: return the ticket to the original key without moving the key.
    gate.put(unsafe { guard.borrow_guard_key() }, Tracked(ticket));
}

/// # Safety
/// A nonnull name is a readable C string that stays unchanged through its
/// last read, including across allocation (I1). It may overlap the destination.
/// Mutation is internally serialized. Callers must synchronize reads of the
/// returned string and must not write or free it.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn textdomain(name: *const c_char) -> *mut c_char {
    let gate = registered_domain();
    let mut guard = gate.lock_word().checked_guard();
    // SAFETY: take and put only borrow this key. All four exits restore its slot
    // before the guard drops. This C entry does not unwind.
    let Tracked(ticket) = gate.take(unsafe { guard.borrow_guard_key() });
    if name.addr() == 0 {
        put_back(gate, &mut guard, Tracked(ticket));
        assert(guard.guard_key().slot_ready());
        return __gettextdomain();
    }
    let (src, len, Tracked(span)) = unsafe { source(name) };
    let Some(n) = domain_count(len) else {
        long_name();
        put_back(gate, &mut guard, Tracked(ticket));
        assert(guard.guard_key().slot_ready());
        return null_mut();
    };
    let p = current(Tracked(&ticket));
    let fresh = p.addr() == 0;
    let (dest, Tracked(block)) = if fresh { allocate() } else { (p, Tracked(None)) };
    if dest.addr() == 0 {
        put_back(gate, &mut guard, Tracked(ticket));
        assert(guard.guard_key().slot_ready());
        return dest;
    }
    let ticket = unsafe { install(src, dest, n, fresh, Tracked(span), Tracked(block), Tracked(ticket)) };
    put_back(gate, &mut guard, ticket);
    assert(guard.guard_key().slot_ready());
    dest
}
}
/// # Safety
/// The key is a caller-owned C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gettext(key: *const c_char) -> *mut c_char {
    unsafe { dgettext(core::ptr::null(), key) }
}
/// # Safety
/// The two keys must satisfy the native translation C string contract.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ngettext(
    key: *const c_char,
    plural: *const c_char,
    n: u64,
) -> *mut c_char {
    unsafe { dngettext(core::ptr::null(), key, plural, n) }
}
