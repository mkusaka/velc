use crate::caller::{Room, Text};
#[cfg(verus_keep_ghost)]
use crate::caller::{lendable, pointing};
use crate::ether_checked::{end_ok, field_offset, hex_pair, octet, valid_delim};
use crate::legacy::unsigned;
use core::ffi::{c_char, c_int};
use core::ptr;
use vstd::prelude::*;

verus! {
#[repr(C)]
pub struct EtherAddr {
    octets: [u8; 6],
}
}

#[repr(C, align(4))]
pub struct In6Addr {
    octets: [u8; 16],
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub static in6addr_any: In6Addr = In6Addr { octets: [0; 16] };

#[cfg_attr(not(test), unsafe(no_mangle))]
pub static in6addr_loopback: In6Addr = In6Addr {
    octets: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1],
};

verus! {
/// The six octets of a text. None if it has another form.
#[inline(always)]
fn parse(mut text: Text<'_, u8>) -> Option<[u8; 6]> {
    let mut parsed = [0u8; 6];
    let mut i = 0usize;
    while i < 6
        invariant i <= 6,
        decreases 6 - i,
    {
        if !valid_delim(i, *text.peek()) { return None; }
        if i != 0 { text.skip(); }
        let (n, end) = unsigned(&text, 16);
        text = text.beyond(end);
        match octet(n) {
            Some(byte) => { parsed[i] = byte; }
            None => { return None; }
        }
        i += 1;
    }
    if end_ok(*text.peek()) { Some(parsed) } else { None }
}

/// # Safety
/// As for `ether_aton_r`.
#[inline(always)]
unsafe fn read_address(input: *const u8, output: *mut u8) -> bool
    requires pointing(input as *mut u8), lendable(output, 6),
{
    // SAFETY: caller contract.
    let Some(parsed) = parse(unsafe { Text::bytes(input) }) else { return false; };
    // SAFETY: caller contract; the text is not used any more.
    let mut out = unsafe { Room::new(output, 6) };
    out.copy(&parsed);
    true
}

/// Octet `i` of an address, as it is now.
///
/// # Safety
/// `input` has six octets with a value.
#[verifier::external_body]
#[inline(always)]
unsafe fn octet_at(input: *const u8, i: usize) -> u8
    requires i < 6,
{
    // SAFETY: the contract.
    unsafe { input.add(i).read() }
}

/// # Safety
/// As for `ether_ntoa_r`.
#[inline(always)]
unsafe fn write_address(input: *const u8, output: *mut u8)
    requires lendable(output, 18),
{
    // SAFETY: caller contract.
    let mut out = unsafe { Room::new(output, 18) };
    let mut i = 0usize;
    while let Some(at) = field_offset(i)
        invariant i <= 6, out.all().len() == 18,
        decreases 6 - i,
    {
        // SAFETY: caller contract.
        let (high, low) = hex_pair(unsafe { octet_at(input, i) });
        if i != 0 { out.set(at - 1, b':'); }
        out.set(at, high);
        out.set(at + 1, low);
        out.set(at + 2, 0);
        i += 1;
    }
}
}

static mut ATON: EtherAddr = EtherAddr { octets: [0; 6] };
static mut NTOA: [c_char; 18] = [0; 18];

/// # Safety
/// Input is a readable C string; output is valid for writing an EtherAddr.
/// The output is not written at all unless the whole parse succeeds.
/// Input may overlap output; no Rust borrow is created into either region.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn ether_aton_r(
    input: *const c_char,
    output: *mut EtherAddr,
) -> *mut EtherAddr {
    // SAFETY: the same contract.
    if unsafe { read_address(input.cast(), output.cast()) } {
        output
    } else {
        ptr::null_mut()
    }
}

/// # Safety
/// As ether_aton_r but uses separate shared static storage; caller must exclude
/// concurrent calls and concurrent access to the previously returned storage.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn ether_aton(input: *const c_char) -> *mut EtherAddr {
    unsafe { ether_aton_r(input, &raw mut ATON) }
}

/// # Safety
/// Input is readable for six bytes and output writable for 18 bytes. If the
/// regions overlap, the next octet is read after the previous formatting step,
/// including the transient NUL; this follows the native sequential C behavior.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn ether_ntoa_r(input: *const EtherAddr, output: *mut c_char) -> *mut c_char {
    // SAFETY: the same contract.
    unsafe { write_address(input.cast(), output.cast()) };
    output
}

/// # Safety
/// As ether_ntoa_r but uses separate shared static storage; caller must exclude
/// concurrent calls and concurrent use of the previously returned string.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn ether_ntoa(input: *const EtherAddr) -> *mut c_char {
    unsafe { ether_ntoa_r(input, (&raw mut NTOA).cast()) }
}

verus! {
// musl v1.2.6 reference-empty ABI entries. None reads a pointer, writes
// errno or outputs, parses a line, or consults a host database.
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.ether_line")]
pub extern "C" fn ether_line(
    _line: *const c_char,
    _address: *mut EtherAddr,
    _hostname: *mut c_char,
) -> (r: c_int)
    ensures r == -1,
{
    -1
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.ether_ntohost")]
pub extern "C" fn ether_ntohost(_hostname: *mut c_char, _address: *const EtherAddr) -> (r: c_int)
    ensures r == -1,
{
    -1
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.ether_hostton")]
pub extern "C" fn ether_hostton(_hostname: *const c_char, _address: *mut EtherAddr) -> (r: c_int)
    ensures r == -1,
{
    -1
}
}
