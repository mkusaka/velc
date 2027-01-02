//! Native spawn action list operations, from musl src/process/posix_spawn_file_actions_*.c.
use super::*;
use crate::{
    posix_spawn_file_actions_addclose, posix_spawn_file_actions_adddup2,
    posix_spawn_file_actions_addfchdir_np, posix_spawn_file_actions_init,
};
#[path = "calls.rs"]
mod calls;

#[repr(C)]
struct Image {
    prefix: [i32; 2],
    head: MaybeUninit<*mut Action>,
    tail: [i32; 16],
}
const _: () = assert!(size_of::<Image>() == 80 && offset_of!(Image, head) == 8);

#[kani::proof]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn init_list() {
    let old: ([i32; 2], [i32; 16]) = kani::any();
    let old_head = if kani::any() {
        MaybeUninit::new(calls::Argument::free())
    } else {
        MaybeUninit::uninit()
    };
    let mut a = Image {
        prefix: old.0,
        head: old_head,
        tail: old.1,
    };
    let before: i32 = kani::any();
    unsafe {
        calls::ERRNO = before;
        let status = posix_spawn_file_actions_init((&raw mut a).cast(), Tracked::assume_new());
        kani::assert(
            status == 0 && a.head.assume_init().is_null(),
            "spawn action init clears the head",
        );
        let at = usize::from(kani::any::<u8>() & 15);
        assert!(a.prefix[at & 1] == old.0[at & 1] && a.tail[at] == old.1[at]);
        assert!(calls::ERRNO == before);
    }
}

static mut BLOCK: *mut Action = null_mut();
static mut ALLOC: Option<usize> = None;
static mut ALLOC_BEFORE: i32 = 0;
static mut ALLOC_ERROR: i32 = 0;

#[repr(C, align(16))]
struct BlockImage {
    left: [u64; 2],
    action: MaybeUninit<Action>,
    right: u64,
}

fn get_block(size: usize) -> (*mut Action, Tracked<heap::Fresh<PointsToRaw>>) {
    unsafe {
        let old = ALLOC;
        assert!(old.is_none());
        kani::assert(
            calls::ERRNO == ALLOC_BEFORE,
            "spawn allocator sees the incoming errno",
        );
        ALLOC = Some(size);
        if BLOCK.is_null() {
            calls::ERRNO = ALLOC_ERROR;
        }
        (BLOCK, Tracked::assume_new())
    }
}

#[kani::proof]
#[kani::stub(obtain, get_block)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn descriptor_actions() {
    use calls::Argument;
    let (op, have_head, allocated, from, to, before): (u8, bool, bool, i32, i32, i32) = kani::any();
    let (prefix, tail): ([i32; 2], [i32; 16]) = kani::any();
    let (old_kind, old_fd, old_src, old_flags, old_mode): (u32, i32, i32, i32, u32) = kani::any();
    let older: *mut Action = Argument::free();
    let mut previous = Action {
        next: older,
        prev: null_mut(),
        kind: old_kind,
        fd: old_fd,
        source: old_src,
        flags: old_flags,
        mode: old_mode,
    };
    let prev = if have_head {
        &raw mut previous
    } else {
        null_mut()
    };
    let mut a = Image {
        prefix,
        head: MaybeUninit::new(prev),
        tail,
    };
    let (left, right): ([u64; 2], u64) = kani::any();
    let mut block = BlockImage {
        left,
        action: MaybeUninit::uninit(),
        right,
    };
    let p = if allocated {
        block.action.as_mut_ptr()
    } else {
        null_mut()
    };
    unsafe {
        let error = i32::from(kani::any::<u16>() % 4095) + 1;
        BLOCK = p;
        ALLOC_BEFORE = before;
        ALLOC_ERROR = error;
        calls::ERRNO = before;
        let a_ptr = (&raw mut a).cast();
        let (status, valid, kind, fd, source) = match op {
            0 => (
                posix_spawn_file_actions_addclose(a_ptr, from),
                from >= 0,
                1,
                from,
                0,
            ),
            1 => (
                posix_spawn_file_actions_adddup2(a_ptr, from, to),
                from >= 0 && to >= 0,
                2,
                to,
                from,
            ),
            _ => (
                posix_spawn_file_actions_addfchdir_np(a_ptr, from),
                from >= 0,
                5,
                from,
                0,
            ),
        };
        let actual = ALLOC;
        let succeed = valid && allocated;
        assert!(actual == valid.then_some(40));
        assert!(
            status
                == if !valid {
                    9
                } else if !allocated {
                    12
                } else {
                    0
                }
        );
        if succeed {
            let action = &*p;
            kani::assert(
                action.kind == kind && action.fd == fd && action.source == source,
                "spawn descriptor action preserves kind and both operands",
            );
            assert!(action.next == prev && action.prev.is_null() && a.head.assume_init() == p);
            assert!(action.flags == 0 && action.mode == 0);
            if have_head {
                assert!(previous.prev == p);
            }
        } else {
            assert!(a.head.assume_init() == prev && previous.prev.is_null());
        }
        assert!(
            previous.next == older
                && previous.kind == old_kind
                && previous.fd == old_fd
                && previous.source == old_src
                && previous.flags == old_flags
                && previous.mode == old_mode
        );
        let at = usize::from(kani::any::<u8>() & 15);
        assert!(a.prefix[at & 1] == prefix[at & 1] && a.tail[at] == tail[at]);
        assert!(block.left[0] == left[0] && block.left[1] == left[1] && block.right == right);
        kani::assert(
            calls::ERRNO == if valid && !allocated { error } else { before },
            "spawn preserves the allocator errno effect",
        );
    }
}
