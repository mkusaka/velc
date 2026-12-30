//! Verified state/slot transitions executed by the actual static CRT.
use vstd::prelude::*;

verus! {
// Numbers in the raw call interface, before the Arm translation. The fallback
// after an unsuccessful exit_group must keep the original signed status.
#[inline(always)]
pub(super) fn exit_requests(status: i32) -> (r: (usize, usize, usize))
    ensures r.0 == 231, r.1 == 60, r.2 == status as usize,
        r.2 as i32 == status, r.2 as u8 == status as u8,
{
    assert(status as usize as i32 == status && status as usize as u8 == status as u8) by(bit_vector);
    (231, 60, status as usize)
}

pub const CAPACITY: usize = 32;
pub const ENTRY_SIZE: usize = 24;
pub const ENTRIES_OFFSET: usize = 16;
pub const BLOCK_SIZE: usize = ENTRIES_OFFSET + CAPACITY * ENTRY_SIZE;

#[derive(Clone, Copy)]
pub enum Phase { Collecting, Draining, Drained }

pub struct Slot {
    pub index: usize,
    pub new_len: usize,
}

pub enum Register { Reject, First, Grow, Put(Slot), Corrupt }
pub enum Drain { Done(Phase), Drop, Invoke(Slot), Corrupt }

#[inline(always)]
pub(super) fn begin(p: Phase) -> (r: Option<Phase>)
    ensures
        r.is_some() <==> matches!(p, Phase::Collecting),
        r.is_some() ==> matches!(r.unwrap(), Phase::Draining),
{
    match p {
        Phase::Collecting => Some(Phase::Draining),
        Phase::Draining | Phase::Drained => None,
    }
}

// The pinned quick-exit registry is independent of the expandable atexit
// registry. State transitions are linearized by the runtime registry gate.
pub(super) fn quick_push(n:usize)->(s:Option<Slot>)
    ensures s.is_some()==(n<32),
        s.is_some() ==> s.unwrap().index==n && s.unwrap().index<32
            && s.unwrap().new_len as int==n as int+1 && s.unwrap().new_len<=32
{if n<32 {Some(Slot { index:n, new_len:n+1 })}else{None}}
pub(super) fn quick_pop(n:usize)->(s:Option<usize>)
    ensures s.is_some()==(0<n<=32),s.is_some() ==> s.unwrap() as int+1==n && s.unwrap()<32
{if n>0 && n<=32 {Some(n-1)}else{None}}
pub(super) fn wake_exit_waiter(state:u32)->(r:bool)
    ensures r==(state==2)
{state==2}
pub proof fn quick_lifo(history:Seq<int>,id:int,slot:usize)
    requires history.len()<32, slot as int==history.len()
    ensures history.push(id)[slot as int]==id && history.push(id).drop_last() =~= history
{}
pub open spec fn slot_in_block(i: usize) -> bool {
    i < CAPACITY && (i as int * ENTRY_SIZE as int + ENTRIES_OFFSET as int + ENTRY_SIZE as int)
        <= BLOCK_SIZE as int
}

#[inline(always)]
pub(super) fn first_slot() -> (r: Slot)
    ensures r.index == 0, r.new_len == 1, slot_in_block(r.index),
{
    Slot { index: 0, new_len: 1 }
}

#[inline(always)]
pub(super) fn register(p: Phase, head_len: Option<usize>) -> (r: Register)
    ensures
        matches!(r, Register::Reject) <==> matches!(p, Phase::Drained),
        !matches!(p, Phase::Drained) ==> match (head_len, r) {
            (None, Register::First) => true,
            (Some(n), Register::Grow) => n == CAPACITY,
            (Some(n), Register::Corrupt) => n > CAPACITY,
            (Some(n), Register::Put(s)) => n < CAPACITY && s.index == n
                && s.new_len as int == n as int + 1 && s.new_len <= CAPACITY
                && slot_in_block(s.index),
            _ => false,
        }
{
    if let Phase::Drained = p {
        return Register::Reject;
    }
    match head_len {
        None => Register::First,
        Some(n) => {
            if n == CAPACITY { Register::Grow }
            else if n > CAPACITY { Register::Corrupt }
            else { Register::Put(Slot { index: n, new_len: n + 1 }) }
        }
    }
}

#[inline(always)]
pub(super) fn drain(p: Phase, head_len: Option<usize>) -> (r: Drain)
    ensures if matches!(p, Phase::Draining) { match (head_len, r) {
        (None, Drain::Done(next)) => matches!(next, Phase::Drained),
        (Some(n), Drain::Drop) => n == 0,
        (Some(n), Drain::Corrupt) => n > CAPACITY,
        (Some(n), Drain::Invoke(s)) => 0 < n <= CAPACITY && s.index as int == n as int - 1
            && s.new_len == s.index && slot_in_block(s.index),
        _ => false,
    } } else { matches!(r, Drain::Corrupt) },
{
    if !matches!(p, Phase::Draining) { return Drain::Corrupt; }
    match head_len {
        None => Drain::Done(Phase::Drained),
        Some(n) => {
            if n == 0 { Drain::Drop }
            else if n > CAPACITY { Drain::Corrupt }
            else { let i = n - 1; Drain::Invoke(Slot { index: i, new_len: i }) }
        }
    }
}

// Logical block-stack semantics independently of callback pointer bits. The
// prefix is the callbacks in older blocks, followed by the current block's
// initialized prefix. The actual raw block code must implement these
// transition effects (see checked numeric locations and trust documentation).
pub open spec fn contents(prefix: Seq<int>, head: Seq<int>) -> Seq<int> {
    prefix + head
}

pub proof fn push_to_block(prefix: Seq<int>, head: Seq<int>, callback: int, s: Slot)
    requires s.index as int == head.len(), s.new_len as int == head.len() + 1,
    ensures
        contents(prefix, head.push(callback)) =~= contents(prefix, head).push(callback),
        head.push(callback)[s.index as int] == callback,
        head.push(callback).len() == s.new_len,
{
    assert(contents(prefix, head.push(callback)) =~= contents(prefix, head).push(callback));
}

pub proof fn push_to_new_block(prefix: Seq<int>, head: Seq<int>, callback: int)
    ensures contents(contents(prefix, head), seq![callback])
        =~= contents(prefix, head).push(callback),
{
    assert(contents(contents(prefix, head), seq![callback]) =~= contents(prefix, head).push(callback));
}

pub proof fn drop_empty_block(prefix: Seq<int>)
    ensures contents(prefix, Seq::empty()) =~= prefix,
{
    assert(contents(prefix, Seq::empty()) =~= prefix);
}

pub proof fn pop_before_callback(prefix: Seq<int>, head: Seq<int>, s: Slot)
    requires head.len() > 0, s.index as int == head.len() - 1, s.new_len == s.index,
    ensures
        contents(prefix, head).last() == head[s.index as int],
        contents(prefix, head.drop_last()) =~= contents(prefix, head).drop_last(),
        head.drop_last().len() == s.new_len,
{
    assert(contents(prefix, head).last() == head[s.index as int]);
    assert(contents(prefix, head.drop_last()) =~= contents(prefix, head).drop_last());
}

pub proof fn register_during_callback(prefix: Seq<int>, head: Seq<int>, s: Slot, added: int)
    requires 0 < head.len() <= CAPACITY, s.index as int == head.len() - 1, s.new_len == s.index,
    ensures
        contents(prefix, head.drop_last().push(added)).last() == added,
        contents(prefix, head.drop_last().push(added)).drop_last()
            =~= contents(prefix, head).drop_last(),
{
    pop_before_callback(prefix, head, s);
    let put = Slot { index: s.index, new_len: (s.index + 1) as usize };
    push_to_block(prefix, head.drop_last(), added, put);
    let actual = contents(prefix, head.drop_last().push(added));
    let after_pop = contents(prefix, head).drop_last();
    assert(actual =~= after_pop.push(added));
    assert(actual.drop_last() =~= after_pop);
}
}
