use super::*;

static mut ERRNO: i32 = 0;

unsafe extern "C" fn slot() -> *mut i32 {
    &raw mut ERRNO
}

#[kani::proof]
#[kani::stub(crate::streams::__errno_location, slot)]
fn check_refuse() {
    let fd: i32 = kani::any();
    let e: i32 = kani::any();
    File::borrowed(fd, |file| {
        let mut stream = unsafe { Stream::new(file) };
        let r = stream.refuse(e);
        ensures!(refuse);
    });
}

fn status(buffer: &Buffer) -> (usize, bool, bool, usize, usize, usize) {
    (
        buffer.capacity(),
        buffer.reading(),
        buffer.writing(),
        buffer.unread(),
        buffer.pending(),
        buffer.room(),
    )
}

#[kani::proof]
fn check_buffer() {
    let mut storage = [0u8; 12];
    let capacity = kani::any_where(|n: &usize| *n <= 4);
    let value = kani::any();
    let writing = kani::any();
    File::borrowed(-1, |file| {
        let before = {
            let buffer = unsafe { file.buffer() };
            unsafe { buffer.replace(storage.as_mut_ptr().add(8), capacity) };
            if writing {
                buffer.start_writing();
            }
            status(buffer)
        };
        let mut stream = unsafe { Stream::new(file) };
        let (loan, changed) = {
            let buffer = stream.buffer();
            let loan = status(buffer);
            if writing {
                let _ = buffer.put(value);
            }
            (loan, status(buffer))
        };
        let after = status(unsafe { file.buffer() });
        ensures!(buffer);
    });
}

#[kani::proof]
fn check_start() {
    File::borrowed(kani::any(), |file| {
        let mut stream = unsafe { Stream::new(file) };
        let r = stream.start();
        ensures!(start);
    });
}

#[kani::proof]
fn check_line_byte() {
    let mut storage = [0u8; crate::buffer_math::UNGET + 1];
    let line: bool = kani::any();
    File::borrowed(kani::any(), |file| {
        if line {
            assert!(
                unsafe {
                    streams::setvbuf(
                        core::ptr::from_ref(file).cast(),
                        storage.as_mut_ptr(),
                        1,
                        storage.len(),
                        Tracked::assume_new(),
                        Tracked::assume_new(),
                        Tracked::assume_new(),
                    )
                } == 0
            );
        }
        let stream = unsafe { Stream::new(file) };
        let r = stream.line_byte();
        ensures!(line_byte);
    });
}
