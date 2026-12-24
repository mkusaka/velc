use crate::ether_checked::{end_ok, field_offset, hex_pair, octet, valid_delim};
use core::ffi::{c_char, c_int, c_ulong};
use core::ptr;

unsafe extern "C" {
    fn strtoul(input: *const c_char, end: *mut *mut c_char, radix: c_int) -> c_ulong;
}

#[repr(C)]
pub struct EtherAddr {
    octets: [u8; 6],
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

static mut ATON: EtherAddr = EtherAddr { octets: [0; 6] };
static mut NTOA: [c_char; 18] = [0; 18];

/// # Safety
/// Input is a readable C string; output is valid for writing an EtherAddr.
/// The output is not written at all unless the whole parse succeeds.
/// Input may overlap output; no Rust borrow is created into either region.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn ether_aton_r(
    mut input: *const c_char,
    output: *mut EtherAddr,
) -> *mut EtherAddr {
    let mut parsed = [0; 6];
    for (i, byte) in parsed.iter_mut().enumerate() {
        if !valid_delim(i, unsafe { input.cast::<u8>().read() }) {
            return ptr::null_mut();
        }
        if i != 0 {
            input = unsafe { input.add(1) };
        }
        // Exactly the ordinary libc strtoul C contract: end is initialized to a
        // location within the original input through NUL, including on failure.
        let mut end = ptr::null_mut();
        let n = unsafe { strtoul(input, &mut end, 16) };
        input = end.cast_const();
        let Some(narrowed) = octet(n) else {
            return ptr::null_mut();
        };
        *byte = narrowed;
    }
    if !end_ok(unsafe { input.cast::<u8>().read() }) {
        return ptr::null_mut();
    }
    unsafe { output.write(EtherAddr { octets: parsed }) };
    output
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
    let mut i = 0;
    while let Some(at) = field_offset(i) {
        let (high, low) = hex_pair(unsafe { input.cast::<u8>().add(i).read() });
        unsafe {
            if i != 0 {
                output.add(at - 1).write(b':' as c_char);
            }
            output.add(at).write(high as c_char);
            output.add(at + 1).write(low as c_char);
            output.add(at + 2).write(0);
        }
        i += 1;
    }
    output
}

/// # Safety
/// As ether_ntoa_r but uses separate shared static storage; caller must exclude
/// concurrent calls and concurrent use of the previously returned string.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn ether_ntoa(input: *const EtherAddr) -> *mut c_char {
    unsafe { ether_ntoa_r(input, (&raw mut NTOA).cast()) }
}

// musl v1.2.6 reference-empty ABI entries. None reads a pointer, writes
// errno or outputs, parses a line, or consults a host database.
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.ether_line")]
pub extern "C" fn ether_line(
    _line: *const c_char,
    _address: *mut EtherAddr,
    _hostname: *mut c_char,
) -> c_int {
    -1
}

#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.ether_ntohost")]
pub extern "C" fn ether_ntohost(_hostname: *mut c_char, _address: *const EtherAddr) -> c_int {
    -1
}

#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.ether_hostton")]
pub extern "C" fn ether_hostton(_hostname: *const c_char, _address: *mut EtherAddr) -> c_int {
    -1
}
