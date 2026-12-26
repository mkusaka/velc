//! What the loader asks of the C library and the kernel, one call at a time.
use super::layout::Image;
use super::mapping::LIMIT;
use super::shelf::Shelf;
use super::space::Space;
use core::ffi::{CStr, c_char, c_void};
use core::{mem::MaybeUninit, ptr};
use vstd::prelude::*;

unsafe extern "C" {
    fn open(path: *const c_char, flags: i32, ...) -> i32;
    fn close(fd: i32) -> i32;
    fn fstat(fd: i32, info: *mut NativeStat) -> i32;
    fn readlink(p: *const c_char, b: *mut c_char, n: usize) -> isize;
    fn malloc(bytes: usize) -> *mut c_void;
    fn free(p: *mut c_void);
    fn _Exit(status: i32) -> !;
    fn __velc_tls_next() -> usize;
    fn __velc_tls_install(
        id: usize,
        source: usize,
        files: usize,
        memory: usize,
        align: usize,
    ) -> bool;
    fn __tls_get_addr(request: *const usize) -> usize;
}

#[cfg(target_arch = "x86_64")]
const NOFOLLOW: i32 = 0x20000;
#[cfg(target_arch = "aarch64")]
const NOFOLLOW: i32 = 0x8000;

/// Zeroed cells from the C library, or null.
pub unsafe fn zeroed<T>(count: usize) -> *mut T {
    let Some(bytes) = count.checked_mul(size_of::<T>()) else {
        return ptr::null_mut();
    };
    unsafe {
        let p = malloc(bytes);
        if !p.is_null() {
            ptr::write_bytes(p.cast::<u8>(), 0, bytes);
        }
        p.cast()
    }
}

verus! {

/// `struct stat` of the kernel.
#[cfg(target_arch = "x86_64")]
#[repr(C)]
pub struct NativeStat {
    pub dev: u64,
    pub ino: u64,
    pub links: u64,
    pub mode: u32,
    pub uid: u32,
    pub gid: u32,
    pub unused: u32,
    pub rdev: u64,
    pub size: i64,
    pub remaining: [i64; 11],
}
#[cfg(target_arch = "aarch64")]
#[repr(C)]
pub struct NativeStat {
    pub dev: u64,
    pub ino: u64,
    pub mode: u32,
    pub links: u32,
    pub uid: u32,
    pub gid: u32,
    pub rdev: u64,
    pub unused: u64,
    pub size: i64,
    pub remaining: [i64; 9],
}

/// The bytes of a C string, with the zero byte.
pub open spec fn cstring(s: Seq<u8>) -> bool {
    &&& s.len() > 0 && s.last() == 0
    &&& forall|i: int| 0 <= i < s.len() - 1 ==> #[trigger] s[i] != 0
}

/// A string of a space, up to the first zero byte.
#[verifier::external_body]
pub fn text(p: usize, Tracked(space): Tracked<&'static Space>, Ghost(end): Ghost<usize>) -> (r: &'static [u8])
    requires 0 < p <= end, space.text(p as int, end + 1), space.byte(end) == 0,
    ensures cstring(r@), r@.len() <= end - p + 1,
{
    // SAFETY: the precondition; a zero byte is there, and nobody changes the bytes.
    unsafe { CStr::from_ptr(ptr::with_exposed_provenance(p)) }.to_bytes_with_nul()
}

/// The duty to free a name.
#[verifier::external_body]
pub tracked struct NameLease {}

impl NameLease {
    pub uninterp spec fn at(self) -> int;
}

/// A copy of a string from the allocator, or zero.
#[verifier::external_body]
pub fn keep_name(path: &[u8]) -> (r: (usize, Tracked<&'static Space>, Ghost<usize>, Tracked<NameLease>))
    requires cstring(path@),
    ensures r.0 != 0 ==> {
        &&& r.0 <= r.2@ < usize::MAX && r.1@.text(r.0 as int, r.2@ + 1) && r.1@.byte(r.2@) == 0
        &&& r.3@.at() == r.0
    },
{
    // SAFETY: new memory of this length, which only this record uses.
    unsafe {
        let name = malloc(path.len()).cast::<u8>();
        if !name.is_null() {
            ptr::copy_nonoverlapping(path.as_ptr(), name, path.len());
        }
        (name.expose_provenance(), Tracked::assume_new(), Ghost::assume_new(), Tracked::assume_new())
    }
}

/// # Safety
/// Nothing reads the name afterwards. The lease shows that it is one of
/// `keep_name` and that it is freed at most once.
#[verifier::external_body]
pub unsafe fn free_name(name: usize, Tracked(lease): Tracked<NameLease>)
    requires lease.at() == name,
{
    // SAFETY: the condition above.
    unsafe { free(ptr::with_exposed_provenance_mut(name)) }
}

/// Give the cells of an array of `Shelf::fresh` back to the allocator.
#[verifier::external_body]
pub fn discard<T>(mut cells: Shelf<T>) {
    // SAFETY: the array is given up, and this crate makes arrays only with `fresh`.
    unsafe { free(cells.take().cast()) }
}

/// `open` to read. The last name of `path` may not be a link if `strict`.
#[verifier::external_body]
pub fn open_file(path: &[u8], strict: bool) -> i32
    requires cstring(path@),
{
    // SAFETY: a C string that is borrowed for the call.
    unsafe { open(path.as_ptr().cast(), 0x80800 | if strict { NOFOLLOW } else { 0 }) }
}

/// `close` of a descriptor of this load.
#[verifier::external_body]
pub fn close_file(fd: i32) {
    // SAFETY: a system call that uses no memory.
    unsafe { close(fd) };
}

#[verifier::external_body]
pub fn status(fd: i32) -> Option<NativeStat> {
    let mut info = MaybeUninit::<NativeStat>::zeroed();
    // SAFETY: the kernel writes the structure, which is integers only.
    unsafe {
        if fstat(fd, info.as_mut_ptr()) != 0 { return None; }
        Some(info.assume_init())
    }
}

/// The path of the program, without a zero byte.
#[verifier::external_body]
pub fn own_path(buf: &mut [u8; 4096]) -> (r: isize)
    ensures r <= 4096,
{
    // SAFETY: the buffer is borrowed and has the length that is given.
    unsafe { readlink(c"/proc/self/exe".as_ptr(), buf.as_mut_ptr().cast(), buf.len()) }
}

/// End the process.
#[verifier::external_body]
pub fn give_up_process() -> !
{
    // SAFETY: it asks for nothing.
    unsafe { _Exit(127) }
}

/// The number that the next module with thread-local data gets, or zero.
#[verifier::external_body]
pub fn next_tls() -> usize {
    // SAFETY: a function of velc that asks for nothing.
    unsafe { __velc_tls_next() }
}

/// Every thread copies the template of the image from here on, so the image
/// has to stay mapped. False if `id` is not the next number.
#[verifier::external_body]
pub fn install_tls(id: usize, image: &Image) -> bool
    requires image.valid(), image.tls.memory > 0,
{
    let tls = image.tls;
    // SAFETY: the bytes of the template are in the segment of the image.
    unsafe { __velc_tls_install(id, tls.start, tls.files, tls.memory, tls.align) }
}

/// The address of a byte in the block that this thread has of a module.
#[verifier::external_body]
pub fn tls_address(module: usize, offset: usize) -> usize {
    // SAFETY: two words that are live for the call. An unknown module gives zero.
    unsafe { __tls_get_addr([module, offset].as_ptr()) }
}

}

const _: () = {
    assert!(LIMIT <= i64::MAX as usize);
    assert!(
        size_of::<NativeStat>()
            == if cfg!(target_arch = "x86_64") {
                144
            } else {
                128
            }
    );
    assert!(core::mem::offset_of!(NativeStat, size) == 48);
    assert!(
        core::mem::offset_of!(NativeStat, mode)
            == if cfg!(target_arch = "x86_64") { 24 } else { 16 }
    );
};
