//! Native configuration queries in musl src/{conf/confstr,legacy/getpagesize}.c.
use super::*;
#[path = "calls.rs"]
mod calls;

#[kani::proof]
#[kani::unwind(16)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn string_setting() {
    use core::mem::MaybeUninit;
    let (key, len, before): (i32, usize, i32) = kani::any();
    let (initialized, use_buffer): (bool, bool) = kani::any();
    let at = usize::from(kani::any::<u8>() & 15);
    let old: u8 = kani::any();
    let mut bytes = [MaybeUninit::<u8>::uninit(); 16];
    if initialized || at == 0 || at == 15 {
        bytes[at].write(old);
    }
    let want: &[u8] = if key == 0 {
        b"/bin:/usr/bin\0"
    } else if key & !4 == 1 || (key as u32).wrapping_sub(1116) <= 35 {
        b"\0"
    } else {
        &[]
    };
    let count = want.len().min(len);
    unsafe {
        let first = bytes.as_mut_ptr().cast::<u8>();
        let out = if count != 0 || use_buffer {
            first.add(1)
        } else {
            calls::Argument::free()
        };
        calls::ERRNO = before;
        let result = confstr(key, out, len);
        kani::assert(
            result == want.len(),
            "confstr returns the complete length with its terminator",
        );
        if (1..=count).contains(&at) {
            assert!(first.add(at).read() == if at == count { 0 } else { want[at - 1] });
        } else if initialized || at == 0 || at == 15 {
            assert!(first.add(at).read() == old);
        }
        assert!(calls::ERRNO == if want.is_empty() { 22 } else { before });
    }
}

static mut PAGES: usize = 0;
static mut PAGES_BEFORE: i32 = 0;
static mut PAGE_QUERIES: usize = 0;
fn pages(tag: usize) -> (usize, i32) {
    kani::assert(tag == 6, "getpagesize queries AT_PAGESZ");
    unsafe {
        assert!(calls::ERRNO == PAGES_BEFORE);
        PAGE_QUERIES += 1;
        (PAGES, 0)
    }
}

#[kani::proof]
#[kani::stub(velc_base::auxv::find, pages)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn kernel_page_size() {
    #[cfg(target_arch = "x86_64")]
    let size = 4096usize;
    #[cfg(target_arch = "aarch64")]
    let size = match kani::any::<u8>() {
        0 => 4096,
        1 => 16384,
        _ => 65536,
    };
    let before = kani::any();
    unsafe {
        PAGES = size;
        PAGES_BEFORE = before;
        calls::ERRNO = before;
    }
    assert!(getpagesize() == size as i32);
    assert!(unsafe { PAGE_QUERIES == 1 && calls::ERRNO == before });
}
