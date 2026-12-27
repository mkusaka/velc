#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
//! `ftw` and `nftw`. A walk keeps the directories above a file in heap frames, not
//! on the stack.
use core::ffi::c_char;
use vstd::prelude::*;
#[path = "../../velc-caller/src/lib.rs"]
mod caller;
mod chain;
#[path = "../../velc-contract/src/errno.rs"]
mod errno;
#[path = "../../velc-regex/src/heap.rs"]
mod heap;
mod path;
mod system;
use chain::{Chain, Place, Stat};
use errno::{errno as err, set_errno as seterr};
use path::{MAX, Path, is_dot, root_base};
use system::{Callback, Dir, Extended, Here, Kind, Plain};
verus! {
#[cfg(velc_posix_ftw)]
const POSIX: bool = true;
#[cfg(not(velc_posix_ftw))]
const POSIX: bool = false;
const D: i32 = 2;
const DNR: i32 = 3;
const DP: i32 = 6;
#[derive(Clone,Copy)]
struct Flags {phys:bool,mount:bool,cwd:bool,depth:bool}
fn options(f:i32)->(r:Flags)
 ensures r.phys==(f&1!=0),r.mount==(f&2!=0),r.cwd==(f&4!=0),r.depth==(f&8!=0)
{Flags{phys:f&1!=0,mount:f&2!=0,cwd:f&4!=0,depth:f&8!=0}}
fn route(mode:u32,phys:bool,depth:bool)->(k:i32)
 ensures k==if mode&0xf000==0x4000{if depth{6i32}else{2i32}}
       else if mode&0xf000==0xa000{if phys{5i32}else{7i32}}else{1i32}
{if mode&0xf000==0x4000{if depth{6}else{2}}else if mode&0xf000==0xa000{if phys{5}else{7}}else{1}}
fn classify_error(e:i32,phys:bool,link:bool)->(r:Option<i32>)
 ensures r==if !phys && e==2 && link{Some(7i32)}else if e==13{Some(4i32)}else{None}
{if !phys && e==2 && link{Some(7)}else if e==13{Some(4)}else{None}}
fn identity(dev:u64,ino:u64,seen_dev:u64,seen_ino:u64)->(yes:bool)
 ensures yes==(dev==seen_dev && ino==seen_ino)
{dev==seen_dev && ino==seen_ino}
fn inspect_child(depth:bool,kind:i32,cycle:bool,budget:i32,posix:bool)->(r:(bool,bool))
 ensures r.0==!depth, r.1==((kind==2 || kind==6) && !cycle && (posix || budget>0))
{(!depth,(kind==2 || kind==6) && !cycle && (posix || budget>0))}
fn child_budget(n:i32)->(b:i32)
 ensures b>=0, n>0 ==> b as int+1==n as int, n<=0 ==> b==0
{if n>0{n-1}else{0}}

fn in_mount(flag:bool,parent:bool,kind:i32,dev:u64,root:u64)->(r:bool)
 ensures r==(!flag || !parent || kind==4 || dev==root)
{!flag || !parent || kind==4 || dev==root}
fn layout(len:usize,slash:bool,child:usize)->(r:Option<(usize,usize,usize)>)
 requires len<=4096
 ensures match r{
  Some((sep,at,end))=>child>0 && child<4096-len && sep<=len && sep<4096 && at==sep+1 && end==at+child && end<=4096 &&
                    sep as int==len as int-(if len>0 && slash{1int}else{0int}),
  None=>child==0 || child>=4096-len}
{if child==0 || child>=4096-len{None}else{
 let sep=if len>0 && slash{len-1}else{len};Some((sep,sep+1,sep+1+child))
}}
#[allow(clippy::manual_range_contains)]
fn next_level(level:i32)->(r:Option<i32>)
 ensures match r{Some(n)=>0<=level<4096 && n as int==level as int+1,None=>level<0 || level>=4096}
{if level<0 || level>=4096{None}else{Some(level+1)}}
fn terminal_error(posix:bool,e:i32)->(r:bool)
 ensures r==(posix && e!=0)
{posix && e!=0}
fn visit_after(depth:bool,cycle:bool)->(r:bool)
 ensures r==(depth && !cycle)
{depth && !cycle}

/// The file at the path and its kind, or errno.
fn metadata(path: &Path, opt: Flags) -> Result<(Stat, i32), i32>
    requires path.wf(),
{
    let mut m = Stat::new();
    if system::look(path, opt.phys, &mut m) {
        return Ok((m, route(m.mode, opt.phys, opt.depth)));
    }
    let e = err();
    let link = !opt.phys && e == 2 && system::look(path, true, &mut m);
    let e = if !opt.phys && e == 2 && !link { err() } else { e };
    match classify_error(e, opt.phys, link) {
        Some(t) => Ok((m, t)),
        None => Err(e),
    }
}

/// Goes to the directory of the file at the path, whose name begins at `base`.
fn enter_parent(path: &mut Path, base: usize) -> (r: bool)
    requires old(path).wf(), base <= MAX,
    ensures final(path).wf(), final(path).len() == old(path).len(),
{
    if base == 0 {
        return !path.slash(0) || system::enter_root();
    }
    let at = if base == 1 { 1 } else { base - 1 };
    let ghost before = *path;
    let c = path.cut(at);
    let r = system::enter(path);
    path.mend(at, c, Ghost(before));
    r
}

/// Calls the function of the caller for the innermost file. It gets the path as it is
/// seen from where the walk began. With FTW_CHDIR the directory of the file is the
/// current one while it runs.
fn call(cb: &Callback, path: &mut Path, chain: &mut Chain, saved: &Option<Here>) -> (r: Result<i32, i32>)
    requires old(path).wf(), old(chain).wf(), old(chain).depth() > 0, old(path).len() == old(chain).last().len,
    ensures
        final(path).wf(), final(path).len() == old(path).len(),
        final(chain).wf(), final(chain).depth() == old(chain).depth(), final(chain).last() == old(chain).last(),
{
    let place = chain.place();
    if saved.is_some() && !enter_parent(path, place.base) {
        return Err(err());
    }
    let state = chain.state();
    let r = cb.visit(path, &state.metadata, state.typ, place.base as i32, place.level);
    let e = err();
    let back = match saved {
        Some(here) => here.go_back(),
        None => true,
    };
    if !back {
        return Err(err());
    }
    seterr(e);
    Ok(r)
}

/// Goes on in a stream that was opened again, where the last one was left.
fn resume(d: &mut Dir, metadata: &Stat, cookie: Option<i64>) -> Result<(), i32> {
    let mut seen = Stat::new();
    if !d.status(&mut seen) {
        return Err(err());
    }
    if !identity(metadata.dev, metadata.ino, seen.dev, seen.ino) {
        return Err(116);
    }
    if let Some(c) = cookie {
        seterr(0);
        d.seek(c);
        let e = err();
        if e != 0 {
            return Err(e);
        }
    }
    Ok(())
}

/// Puts the next name of the directory behind its path. Returns where the name begins
/// and ends, or none at the end of the directory.
#[verifier::exec_allows_no_decreases_clause]  // The file system says how often `.` is there.
fn next(d: &mut Dir, path: &mut Path, len: usize) -> (r: Result<Option<(usize, usize)>, i32>)
    requires old(path).wf(), len <= MAX,
    ensures
        final(path).wf(),
        r matches Ok(Some((base, end))) ==> base <= end <= MAX && final(path).len() == end,
        r matches Ok(None) ==> final(path).len() == old(path).len(),
{
    loop
        invariant path.wf(), len <= MAX, path.len() == old(path).len(),
    {
        if POSIX {
            seterr(0);
        }
        let Some(name) = d.read() else {
            let e = err();
            return if terminal_error(POSIX, e) { Err(e) } else { Ok(None) };
        };
        let name = name.slice();
        if is_dot(name) {
            continue;
        }
        let slash = len > 0 && path.slash(len - 1);
        let Some((sep, base, end)) = layout(len, slash, name.len()) else {
            return Err(36);
        };
        path.append(sep, name);
        return Ok(Some((base, end)));
    }
}

/// The next name in the directory at the path, which is the innermost one.
fn child(path: &mut Path, chain: &mut Chain) -> (r: Result<Option<(usize, usize)>, i32>)
    requires old(path).wf(), old(chain).wf(), old(chain).depth() > 0,
    ensures
        final(path).wf(),
        r matches Ok(Some((base, end))) ==> base <= end <= MAX && final(path).len() == end,
        r matches Ok(None) ==> final(path).len() == old(path).len(),
        final(chain).wf(), final(chain).depth() == old(chain).depth(), final(chain).last() == old(chain).last(),
{
    let len = chain.place().len;
    let state = chain.state();
    if !POSIX {
        return match &mut state.stream {
            Some(d) => next(d, path, len),
            None => Err(err()),
        };
    }
    let Some(mut d) = Dir::open(path) else {
        return Err(err());
    };
    let r = match resume(&mut d, &state.metadata, state.cookie) {
        Ok(()) => next(&mut d, path, len),
        Err(e) => Err(e),
    };
    if let Ok(Some(_)) = r {
        seterr(0);
        let offset = d.tell();
        if offset < 0 {
            let e = err();
            d.close();
            return Err(if e == 0 { 5 } else { e });
        }
        state.cookie = Some(offset);
    }
    d.close();
    r
}

/// Leaves the innermost file, and shortens the path to the one above it.
fn leave(path: &mut Path, chain: &mut Chain)
    requires old(path).wf(), old(chain).wf(), old(chain).depth() > 0,
    ensures
        final(path).wf(), final(chain).wf(), final(chain).depth() == old(chain).depth() - 1,
        final(chain).depth() > 0 ==> final(path).len() == final(chain).last().len,
{
    if let Some(len) = chain.pop() {
        path.end(len);
    }
}

/// What to do after a step.
enum Step {
    /// The caller, or an error, ends the walk.
    End(Result<i32, i32>),
    /// The file is done.
    Leave,
    /// It is a directory whose files come next.
    Inside,
}

/// The first look at the innermost file, which is at the path.
fn arrive(path: &mut Path, cb: &Callback, opt: Flags, saved: &Option<Here>, chain: &mut Chain, root: &mut u64) -> (r: Step)
    requires old(path).wf(), old(chain).wf(), old(chain).depth() > 0, old(path).len() == old(chain).last().len,
    ensures
        final(path).wf(), final(path).len() == old(path).len(),
        final(chain).wf(), final(chain).depth() == old(chain).depth(), final(chain).last() == old(chain).last(),
{
    let (m, mut typ) = match metadata(path, opt) {
        Ok(r) => r,
        Err(e) => return Step::End(Err(e)),
    };
    let first = chain.single();
    let budget = chain.place().budget;
    if first {
        *root = m.dev;
    }
    if !in_mount(opt.mount, !first, typ, m.dev, *root) {
        return Step::Leave;
    }
    let cycle = chain.seen(m.dev, m.ino);
    let state = chain.state();
    state.metadata = m;
    state.entered = true;
    if typ == D || typ == DP {
        match Dir::open(path) {
            None => {
                let e = err();
                if e == 13 { typ = DNR; } else { state.pending = e; }
            }
            Some(d) => {
                if !POSIX && budget > 0 && !cycle { state.stream = Some(d); } else { d.close(); }
            }
        }
    }
    state.typ = typ;
    let (pre, recurse) = inspect_child(opt.depth, typ, cycle, budget, POSIX);
    if pre || !recurse && visit_after(opt.depth, cycle) {
        match call(cb, path, chain, saved) {
            Ok(0) => {}
            r => return Step::End(r),
        }
    }
    if recurse { Step::Inside } else { Step::Leave }
}

/// Visits everything below the frame of the chain.
#[verifier::exec_allows_no_decreases_clause]  // The file system says how many files there are.
fn iterate(path: &mut Path, cb: &Callback, opt: Flags, saved: &Option<Here>, chain: &mut Chain) -> Result<i32, i32>
    requires old(path).wf(), old(chain).wf(), old(chain).depth() > 0 ==> old(path).len() == old(chain).last().len,
    ensures final(path).wf(), final(chain).wf(),
{
    let mut root = 0u64;
    while !chain.empty()
        invariant path.wf(), chain.wf(), chain.depth() > 0 ==> path.len() == chain.last().len,
    {
        if !chain.state().entered {
            match arrive(path, cb, opt, saved, chain, &mut root) {
                Step::End(r) => return r,
                Step::Leave => {
                    leave(path, chain);
                    continue;
                }
                Step::Inside => {}
            }
        }
        let pending = chain.state().pending;
        if pending != 0 {
            return Err(pending);
        }
        match child(path, chain) {
            Err(e) => return Err(e),
            Ok(Some((base, len))) => {
                let above = chain.place();
                let Some(level) = next_level(above.level) else {
                    return Err(36);
                };
                if !chain.push(Place { len, base, level, budget: child_budget(above.budget) }) {
                    return Err(12);
                }
            }
            Ok(None) => {
                if opt.depth {
                    match call(cb, path, chain, saved) {
                        Ok(0) => {}
                        r => return r,
                    }
                }
                leave(path, chain);
            }
        }
    }
    Ok(0)
}

/// Frees what a walk that ended early left.
fn unwind(path: &mut Path, chain: &mut Chain)
    requires old(path).wf(), old(chain).wf(),
    ensures final(chain).wf(), final(chain).depth() == 0,
{
    while !chain.empty()
        invariant path.wf(), chain.wf(),
        decreases chain.depth(),
    {
        leave(path, chain);
    }
}

fn walk(input: &[u8], cb: &Callback, n: i32, flags: i32) -> Result<i32, i32> {
    if input.len() > MAX {
        return Err(36);
    }
    let mut path = Path::new(input);
    let opt = options(flags);
    let saved = if POSIX && opt.cwd {
        match Here::new() {
            None => return Err(err()),
            here => here,
        }
    } else {
        None
    };
    let mut chain = Chain::new();
    let result = if chain.push(Place { len: input.len(), base: root_base(input), level: 0, budget: n }) {
        let r = iterate(&mut path, cb, opt, &saved, &mut chain);
        unwind(&mut path, &mut chain);
        r
    } else {
        Err(12)
    };
    let e = err();
    if let Some(here) = saved {
        here.leave();
    }
    seterr(e);
    result
}
}

/// # Safety
/// As for `nftw`.
unsafe fn start(p: *const c_char, cb: Callback, n: i32, flags: i32) -> i32 {
    let r = system::uncancelled(|| {
        if n <= 0 {
            return Ok(0);
        }
        // SAFETY: the string of the C caller is not null and does not change during the call.
        walk(unsafe { caller::measured(p.cast()) }, &cb, n, flags)
    });
    match r {
        Ok(v) => v,
        Err(e) => {
            seterr(e);
            -1
        }
    }
}
/// # Safety
/// The path is not null and a readable C string and the callback obeys its C ABI and
/// does not unwind. It must not retain or mutate the supplied pointers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ftw(p: *const c_char, f: Plain, n: i32) -> i32 {
    // FTW_PHYS: links are reported and not followed.
    // SAFETY: the contract.
    unsafe { start(p, Callback(Kind::Plain(f)), n, 1) }
}
/// # Safety
/// The path is not null and a readable C string, callback obeys C ABI and does not unwind
/// or mutate/retain callback pointers. Caller serializes process cwd effects
/// of FTW_CHDIR against all other cwd-dependent threads/calls.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nftw(p: *const c_char, f: Extended, n: i32, flags: i32) -> i32 {
    // SAFETY: the contract.
    unsafe { start(p, Callback(Kind::Extended(f)), n, flags) }
}
