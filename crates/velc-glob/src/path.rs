//! The path that a pattern has given so far, and how a pattern is taken apart.
//! Every write is in the buffer, and the buffer always ends with a zero.
use super::caller::{self, Room, at_mut, head};
use vstd::prelude::*;

verus! {
pub const MAX:usize=4096;
#[inline(always)]
pub fn fits(at:usize,len:usize)->(yes:bool)
    ensures yes==((at as int)+(len as int)<4096)
{at<4096 && len<4096-at}

pub struct Path {bytes:[u8;MAX]}
impl Path {
    /// The buffer is a C string.
    pub closed spec fn wf(self)->bool {self.bytes@[MAX-1]==0}
    #[inline(always)]
    pub fn new()->(r:Self)
        ensures r.wf()
    {Self{bytes:[0;MAX]}}
    /// The first `n` bytes.
    #[inline(always)]
    pub fn first(&self,n:usize)->(r:&[u8])
        requires n<=MAX
        ensures r@.len()==n
    {head(self.bytes.as_slice(),n)}
    #[inline(always)]
    fn put(&mut self,at:usize,c:u8)
        requires at<MAX-1,old(self).wf()
        ensures final(self).wf()
    {*at_mut(&mut self.bytes,at)=c;}
    /// End the string here.
    #[inline(always)]
    fn end(&mut self,at:usize)
        requires at<MAX,old(self).wf()
        ensures final(self).wf()
    {*at_mut(&mut self.bytes,at)=0;}
    /// Store a text, a slash if there is one, and a zero. Returns the place of the zero,
    /// or none if there is no room.
    #[inline(always)]
    pub fn write(&mut self,at:usize,text:&[u8],slash:bool)->(r:Option<usize>)
        requires old(self).wf()
        ensures final(self).wf(),r.is_some()==(at+text@.len()+(slash as int)<MAX),
            r.is_some() ==> r.unwrap()==at+text@.len()+(slash as int)
    {
        if !fits(at,text.len()) {return None;}
        let mut end=at+text.len();
        if slash&&end==MAX-1 {return None;}
        Room::over(&mut self.bytes).copy_at(at,text);
        *at_mut(&mut self.bytes,MAX-1)=0;
        if slash {
            self.put(end,47);
            end+=1;
        }
        self.end(end);
        Some(end)
    }
}

/// Character `i` of the pattern, or zero behind it.
#[inline(always)]
pub fn char_of(pattern:&[u8],i:usize)->(r:u8)
    ensures r!=0 ==> i<pattern@.len()<=usize::MAX
{if i<pattern.len() {pattern[i]} else {0}}

/// Copy the part of the pattern without wildcards from `at` on into the path at
/// `pos`. Returns the ends of both behind the last whole component, and the
/// kind of file that this is, as far as it is known. A dangling escape or a path
/// that is too long is a pattern without a match.
pub fn prefix(path:&mut Path,pos:usize,pattern:&[u8],at:usize,kind:u8,mark:bool,escape:bool)
    ->(r:Option<(usize,usize,u8)>)
    requires old(path).wf(),pos<MAX,at<=pattern@.len()<usize::MAX
    ensures final(path).wf(),r.is_some() ==> r.unwrap().0<MAX && r.unwrap().1<=pattern@.len()
{
    let mut pos=pos;
    let mut p=at;
    let mut kind=kind;
    if kind==0&&!mark {kind=8;}
    if char_of(pattern,p)!=0&&kind!=4 {kind=0;}
    while fits(pos,1)&&char_of(pattern,p)==47
        invariant path.wf(),pos<MAX,p<=pattern@.len()
        decreases pattern@.len()-p
    {
        path.put(pos,47);
        pos+=1;
        p+=1;
    }
    let mut q=p;
    let mut next=pos;
    let mut bracket=false;
    let mut overflow=false;
    loop
        invariant path.wf(),pos<=next<MAX,p<=q<=pattern@.len()<usize::MAX
        ensures path.wf(),pos<MAX,p<=pattern@.len()
        decreases pattern@.len()-q
    {
        let mut c=char_of(pattern,q);
        if c==42||c==63||bracket&&c==93 {break;}
        if c==0 {
            if overflow {return None;}
            pos=next;
            p=q;
            break;
        }
        if c==91 {
            bracket=true;
        } else if c==92&&escape {
            if bracket&&char_of(pattern,q+1)==93 {break;}
            q+=1;
            c=char_of(pattern,q);
            if c==0 {return None;}
        }
        if c==47 {
            if overflow {return None;}
            bracket=false;
            p=q+1;
        }
        if fits(next,1) {
            path.put(next,c);
            next+=1;
        } else if bracket {
            overflow=true;
        } else {
            return None;
        }
        if c==47 {pos=next;}
        kind=0;
        q+=1;
    }
    path.end(pos);
    Some((pos,p,kind))
}

#[inline(always)]
pub fn suffix(start:usize,end:usize,has_slash:bool,escape:bool)->(n:usize)
    requires start<=end
    ensures n<=end && (n!=end <==> has_slash && escape && (end-start)%2==1) && (n!=end ==> n as int+1==end)
{if has_slash && escape && (end-start)%2==1 {end-1} else {end}}

/// The end of the component at `at`. A slash behind it that is escaped belongs to the
/// rest, together with its escape.
pub fn component(pattern:&[u8],at:usize,escape:bool)->(r:usize)
    requires at<=pattern@.len()
    ensures at<=r<=pattern@.len()
{
    let mut end=at;
    loop
        invariant at<=end<=pattern@.len()
        ensures at<=end<=pattern@.len()
        decreases pattern@.len()-end
    {
        let c=char_of(pattern,end);
        if c==0||c==47 {break;}
        end+=1;
    }
    if char_of(pattern,end)==0||!escape {return end;}
    let mut start=end;
    while start>at&&*caller::at(pattern,start-1)==92
        invariant at<=start<=end<=pattern@.len()
        decreases start
    {start-=1;}
    suffix(start,end,true,true)
}
/// The end of the user in `~user/rest`.
pub fn user_end(pattern:&[u8])->(r:usize)
    requires pattern@.len()>=1
    ensures 1<=r<=pattern@.len()
{
    let mut end=1;
    while end<pattern.len()&&pattern[end]!=47
        invariant 1<=end<=pattern@.len()
        decreases pattern@.len()-end
    {end+=1;}
    end
}
}
impl Path {
    /// The string, for C.
    #[inline(always)]
    pub fn start(&self) -> *const u8 {
        self.bytes.as_ptr()
    }
}
