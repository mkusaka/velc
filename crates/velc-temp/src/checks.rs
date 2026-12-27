use crate::caller::at;
use vstd::prelude::*;

verus! {
pub const ENTROPY_CAP:usize=256;
pub const WIDTH:usize=6;
pub const ATTEMPT_MAX:usize=100;
pub const ERR_START:usize=usize::MAX-4094;
pub const EIO:i32=5;
pub const EINTR:i32=4;
pub const EEXIST:i32=17;
pub const EINVAL:i32=22;
/// What a template has where the name comes.
#[allow(clippy::byte_char_slices)] // Verus does not know the bytes of a literal.
pub const MARKS:[u8;WIDTH]=[b'X',b'X',b'X',b'X',b'X',b'X'];
pub const O_ACCMODE:i32=0x200003; // musl 03|O_PATH
pub const O_RDWR:i32=2;
pub const O_CREAT:i32=64;
pub const O_EXCL:i32=128;
#[allow(dead_code)] // Verified output excludes O_PATH; the native access-mode mask clears it.
pub const O_PATH:i32=0x200000;
pub const O_TMPFILE_BIT:i32=0x400000;
pub const FILE_MODE:u32=0o600;
pub const DIR_MODE:u32=0o700;
pub const SYS_GETRANDOM:usize=318;
pub const SECURE_RANDOM_FLAGS:u32=0;

#[inline(always)]
pub fn raw_errno(raw:usize)->(r:i32)
    ensures if raw>=ERR_START { 1<=r<=4095 && raw as int+r as int==usize::MAX as int+1 }
        else { r==0 },
{
    if raw>=ERR_START { (usize::MAX-raw+1) as i32 } else { 0 }
}

#[inline(always)]
pub fn allow_entropy(n:usize)->(r:bool)
    ensures r <==> n<=ENTROPY_CAP,
{ n<=ENTROPY_CAP }

pub struct Window { pub start:usize,pub need:usize }

#[inline(always)]
pub fn window(n:usize,done:usize)->(r:Option<Window>)
    requires done<=n<=ENTROPY_CAP,
    ensures match r {
        Some(w)=> done<n && w.start==done && w.need>0 && w.start as int+w.need as int==n as int,
        None=> done==n,
    },
{
    if done==n { None }
    else { Some(Window{start:done,need:n-done}) }
}

pub enum EntropyStep { Progress(usize), Retry, Failure(i32) }

#[inline(always)]
pub fn entropy_step(w:&Window,ret:usize)->(r:EntropyStep)
    requires w.need>0, w.start as int+w.need as int<=ENTROPY_CAP,
    ensures match r {
        EntropyStep::Progress(next)=> ret<ERR_START && 0<ret<=w.need
            && next as int==w.start as int+ret as int
            && w.start<next<=ENTROPY_CAP && next as int<=w.start as int+w.need as int,
        EntropyStep::Retry=> ret>=ERR_START && ret as int+EINTR as int==usize::MAX as int+1,
        EntropyStep::Failure(e)=> (ret>=ERR_START && e>0 && e!=EINTR
                && ret as int+e as int==usize::MAX as int+1)
            || (ret<ERR_START && (ret==0 || ret>w.need) && e==EIO),
    },
{
    let e=raw_errno(ret);
    if e==EINTR { EntropyStep::Retry }
    else if e!=0 { EntropyStep::Failure(e) }
    else if ret==0 || ret>w.need { EntropyStep::Failure(EIO) }
    else { EntropyStep::Progress(w.start+ret) }
}

pub struct Span { pub start:usize,pub end:usize }

#[inline(always)]
pub fn template_span(n:usize,suffix:i32)->(r:Option<Span>)
    ensures match r {
        Some(w)=> suffix>=0 && w.start as int+WIDTH as int==w.end as int
            && w.end as int+suffix as int==n as int && w.start<w.end<=n,
        None=> suffix<0 || n<WIDTH || suffix as int>n as int-WIDTH as int,
    },
{
    if suffix<0 || n<WIDTH || suffix as usize>n-WIDTH { None }
    else {
        let end=n-suffix as usize;
        Some(Span{start:end-WIDTH,end})
    }
}

/// The six bytes of the span are all `X`.
pub open spec fn marked(t:Seq<u8>,span:Span)->bool {
    forall|i:int| span.start<=i<span.end ==> #[trigger] t[i]==b'X'
}

#[inline(always)]
pub fn placeholders(t:&[u8],span:&Span)->(r:bool)
    requires span.start as int+WIDTH as int==span.end as int, span.end<=t.len(),
    ensures r <==> marked(t@,*span),
{
    let p=span.start;
    let t:[u8;WIDTH]=[*at(t,p),*at(t,p+1),*at(t,p+2),*at(t,p+3),*at(t,p+4),*at(t,p+5)];
    let ok=t[0]==b'X' && t[1]==b'X' && t[2]==b'X' && t[3]==b'X' && t[4]==b'X' && t[5]==b'X';
    assert(ok ==> forall|j:int| 0<=j<WIDTH ==> #[trigger] t@[j]==b'X');
    ok
}

#[inline(always)]
pub fn letter(byte:u8)->(result:u8)
    ensures
        result==b'A'+(byte&15)+((byte&16)*2),
        b'A'<=result<=b'P' || b'a'<=result<=b'p',
{
    let nibble=byte&15;
    let lower=byte&16;
    assert(nibble<=15 && (lower==0 || lower==16)) by(bit_vector)
        requires nibble==byte&15, lower==byte&16
    {}
    b'A'+nibble+lower*2
}

pub fn name_letters(seed:&[u8;WIDTH])->(r:[u8;WIDTH])
    ensures forall|i:int| 0<=i<WIDTH ==> (#[trigger] r@[i]==b'A'+(seed@[i]&15)+((seed@[i]&16)*2)
        && (b'A'<=r@[i]<=b'P' || b'a'<=r@[i]<=b'p')),
{
    [letter(seed[0]),letter(seed[1]),letter(seed[2]),letter(seed[3]),letter(seed[4]),letter(seed[5])]
}

pub fn replace(t:&mut [u8],span:&Span,name:&[u8;WIDTH])
    requires span.start as int+WIDTH as int==span.end as int, span.end<=old(t).len(),
    ensures final(t).len()==old(t).len(),
        forall|i:int| 0<=i<old(t).len() ==> #[trigger] final(t)@[i] ==
            if span.start<=i<span.end { name@[i-span.start] } else { old(t)@[i] },
{
    let ghost before=t@;
    let mut j=0;
    while j<WIDTH
        invariant j<=WIDTH, span.start as int+WIDTH as int==span.end as int,
            span.end<=t.len(), t.len()==before.len(),
            forall|i:int| 0<=i<t.len() ==> #[trigger] t@[i] ==
                if span.start<=i<span.start+j { name@[i-span.start] } else { before[i] },
        decreases WIDTH-j,
    {
        let p=span.start+j;
        if p<t.len() && p<span.end { t[p]=name[j]; }
        j+=1;
    }
}

#[inline(always)]
pub fn open_flags(req:i32)->(r:Option<i32>)
    ensures match r {
        Some(flags)=> req&O_TMPFILE_BIT==0 && flags&(O_PATH|O_TMPFILE_BIT)==0
            && flags==(req & !O_ACCMODE)|O_RDWR|O_CREAT|O_EXCL
            && flags&O_ACCMODE==O_RDWR && flags&(O_CREAT|O_EXCL)==(O_CREAT|O_EXCL),
        None=> req&O_TMPFILE_BIT!=0,
    },
{
    if req&O_TMPFILE_BIT!=0 { return None; }
    let f=(req & !O_ACCMODE)|O_RDWR|O_CREAT|O_EXCL;
    assert(f&O_ACCMODE==O_RDWR && f&(O_CREAT|O_EXCL)==(O_CREAT|O_EXCL)
        && f&(O_PATH|O_TMPFILE_BIT)==0) by(bit_vector)
        requires f==(req & !O_ACCMODE)|O_RDWR|O_CREAT|O_EXCL,
            req&O_TMPFILE_BIT==0,
            O_ACCMODE==0x200003, O_RDWR==2, O_CREAT==64, O_EXCL==128,
            O_PATH==0x200000, O_TMPFILE_BIT==0x400000
    {}
    Some(f)
}

#[inline(always)]
pub fn retry(attempts_left:usize,error:i32)->(r:Option<usize>)
    requires 1<=attempts_left<=ATTEMPT_MAX,
    ensures match r {
        Some(n)=> error==EEXIST && 1<=n<attempts_left && n as int+1==attempts_left as int,
        None=> error!=EEXIST||attempts_left==1,
    },
{
    if error==EEXIST && attempts_left>1 { Some(attempts_left-1) } else { None }
}
}
