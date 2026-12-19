//! Wide destinations in the *narrow* scanf grammar. Membership and field
//! width are counted before decoding, over original bytes, like pinned musl.
use super::{error, in_set, scan_budget, space};
use vstd::prelude::*;

verus! {
pub(super) fn text_field(t:u8)->(r:bool)
    ensures r==matches!(t,b'c'|b's'|b'['),
{ matches!(t,b'c'|b's'|b'[') }

pub(super) fn wide_alias(t:u8,plain:bool)->(r:bool)
    ensures r==(plain&&(t==b'C'||t==b'S')),
{ plain&&(t==b'C'||t==b'S') }

fn default_width(t:u8,width:usize)->(r:usize)
    ensures r==if t==b'c' && width==0 {1} else {width},
{ if t==b'c' && width==0 {1} else {width} }

#[derive(Clone,Copy)]
struct Progress {
    bytes:usize,
    written:usize,
}

fn step(old:Progress, complete:bool, width:usize)->(r:Option<Progress>)
    requires old.written<=old.bytes,
    ensures r.is_some() <==> (old.bytes<usize::MAX&&(width==0||old.bytes<width)),
        r.is_some() ==> {
            let p=r.unwrap();
            &&& p.bytes as int==old.bytes as int+1
            &&& p.written as int==old.written as int+if complete {1int}else{0int}
            &&& p.written<=p.bytes
            &&& width==0||p.bytes<=width
        },
{
    if old.bytes==usize::MAX||!scan_budget(width,old.bytes) {return None;}
    Some(Progress {bytes:old.bytes+1,written:old.written + if complete {1}else{0}})
}

fn decode_outcome(code:usize)->(r:u8)
    ensures r<=2,
        (r==0)==(code==usize::MAX),
        (r==1)==(code==usize::MAX-1),
        (r==2)==(code!=usize::MAX && code!=usize::MAX-1),
{if code==usize::MAX{0}else if code==usize::MAX-1{1}else{2}}

fn consume_rejected(initial:bool)->(r:bool)
    ensures r==!initial,
{!initial}

#[derive(Clone,Copy,PartialEq,Eq)]
pub(super) enum Outcome { Complete, Mismatch, Input }

fn publish_end(outcome:Outcome,t:u8,assigned:bool,p:Progress)->(slot:Option<usize>)
    requires p.written<=p.bytes,
    ensures slot.is_some()==(matches!(outcome,Outcome::Complete) && t!=b'c' && assigned),
        slot.is_some() ==> slot.unwrap()==p.written && slot.unwrap()<=p.bytes,
{
    if matches!(outcome,Outcome::Complete) && t!=b'c' && assigned {Some(p.written)}else{None}
}

fn finish(initial:bool,t:u8,read:usize,width:usize)->(r:Outcome)
    ensures
        r==Outcome::Input <==> !initial,
        r==Outcome::Mismatch <==> initial&&(read==0||t==b'c'&&read!=width),
        r==Outcome::Complete <==> initial&&read!=0&&(t!=b'c'||read==width),
{
    if !initial {Outcome::Input}
    else if read==0||t==b'c'&&read!=width {Outcome::Mismatch}
    else {Outcome::Complete}
}
}

#[repr(C)]
struct MbState([u32; 2]);
const _: () = {
    assert!(core::mem::size_of::<MbState>() == 8);
    assert!(core::mem::align_of::<MbState>() == 4);
    assert!(core::mem::size_of::<i32>() == 4);
};
unsafe extern "C" {
    fn mbrtowc(dst: *mut i32, src: *const u8, n: usize, state: *mut MbState) -> usize;
    fn mbsinit(state: *const MbState) -> i32;
}

pub(super) trait Bytes {
    fn next_byte(&mut self) -> Option<u8>;
    fn consume(&mut self) -> bool;
}

pub(super) struct Slice<'a> {
    data: &'a [u8],
    position: usize,
}
impl<'a> Slice<'a> {
    pub(super) fn new(data: &'a [u8], position: usize) -> Self {
        Self { data, position }
    }
    pub(super) fn position(&self) -> usize {
        self.position
    }
}
impl Bytes for Slice<'_> {
    fn next_byte(&mut self) -> Option<u8> {
        self.data.get(self.position).copied()
    }
    fn consume(&mut self) -> bool {
        if self.position >= self.data.len() {
            return false;
        }
        self.position += 1;
        true
    }
}

verus! {
fn wide_heap_extent(n:u64)->(r:Option<u64>)
 ensures r.is_some()==(0<n<=2305843009213693951),
     r.is_some() ==> r.unwrap() as int==4*n && r.unwrap()<=i64::MAX
{if n>0 && n<=2305843009213693951 {Some(n*4)}else{None}}
}
struct Pending {
    ptr: *mut i32,
    cap: usize,
}
impl Drop for Pending {
    #[inline(always)]
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            unsafe { super::free(self.ptr.cast()) };
        }
    }
}
#[allow(clippy::too_many_arguments)]
pub(super) fn field<B: Bytes>(
    input: &mut B,
    format: &[u8],
    pos: usize,
    set: usize,
    t: u8,
    width: usize,
    mut dst: *mut i32,
    allocate: bool,
) -> Outcome {
    let width = default_width(t, width);
    let published = if allocate {
        dst.cast::<*mut i32>()
    } else {
        core::ptr::null_mut()
    };
    let mut pending = Pending {
        ptr: core::ptr::null_mut(),
        cap: 0,
    };
    if !published.is_null() {
        let Some(cap) = super::alloc_initial(t, width) else {
            unsafe { error(75) };
            return Outcome::Input;
        };
        let Some(bytes) = wide_heap_extent(cap as u64) else {
            unsafe { error(75) };
            return Outcome::Input;
        };
        pending.ptr = unsafe { super::malloc(bytes as usize) }.cast();
        if pending.ptr.is_null() {
            return Outcome::Input;
        }
        pending.cap = cap;
        dst = pending.ptr;
    }
    let mut state = MbState([0, 0]);
    let mut progress = Progress {
        bytes: 0,
        written: 0,
    };
    while scan_budget(width, progress.bytes) {
        let Some(b) = input.next_byte() else {
            break;
        };
        if t == b's' && space(b) || t == b'[' && !in_set(format, pos, set, b) {
            let initial = unsafe { mbsinit(&state) } != 0;
            // Pinned musl reads the rejecting byte first. It ungets it only
            // after mbsinit succeeds, so an incomplete codepoint consumes
            // this delimiter; a normal match leaves it unread.
            if consume_rejected(initial) {
                let _ = input.consume();
                return Outcome::Input;
            }
            break;
        }
        if !input.consume() {
            return Outcome::Input;
        }
        let mut wc = 0i32;
        let status = decode_outcome(unsafe { mbrtowc(&mut wc, &b, 1, &mut state) });
        if status == 0 {
            return Outcome::Input;
        }
        let Some(next) = step(progress, status == 2, width) else {
            unsafe {
                error(75);
            }
            return Outcome::Input;
        };
        if status == 2 && !dst.is_null() {
            // C caller owns aligned writable storage for the full field.
            // Only a completed wchar occupies a destination element.
            if !published.is_null() && super::alloc_index(progress.written, pending.cap).is_none() {
                unsafe { error(75) };
                return Outcome::Input;
            }
            unsafe {
                dst.add(progress.written).write(wc);
            }
        }
        progress = next;
        if !published.is_null() && progress.written == pending.cap {
            let Some(cap) = super::alloc_extend(pending.cap) else {
                unsafe { error(75) };
                return Outcome::Input;
            };
            let Some(bytes) = wide_heap_extent(cap as u64) else {
                unsafe { error(75) };
                return Outcome::Input;
            };
            let q: *mut i32 = unsafe { super::realloc(pending.ptr.cast(), bytes as usize) }.cast();
            if q.is_null() {
                return Outcome::Input;
            }
            pending.ptr = q;
            pending.cap = cap;
            dst = q;
        }
    }
    let outcome = finish(unsafe { mbsinit(&state) } != 0, t, progress.bytes, width);
    if let Some(slot) = publish_end(outcome, t, !dst.is_null(), progress) {
        if !published.is_null() && super::alloc_index(slot, pending.cap).is_none() {
            unsafe { error(75) };
            return Outcome::Input;
        }
        unsafe {
            dst.add(slot).write(0);
        }
    }
    if outcome == Outcome::Complete && !published.is_null() {
        unsafe { published.write(pending.ptr) };
        pending.ptr = core::ptr::null_mut();
    }
    outcome
}
