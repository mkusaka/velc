//! The walk through the directories.
#[cfg(verus_keep_ghost)]
use super::path::MAX;
use super::{
    ABORT, MARK, NOESC, NOSPACE, descend,
    errno::Errno,
    fm, keep,
    lists::{Frame, Matches, Stack, append_match},
    path::{Path, component, prefix},
    system::{Dir, Pattern, Report, mode, there},
};
use vstd::prelude::*;

verus! {
/// A place in the tree: the path has `at` characters, the pattern goes on at `from`, and
/// the path has this type.
struct Place {at:usize,from:usize,kind:u8}
enum Next {Go(Place),Error(i32)}

/// Take the pattern from here to its end, or open the directory that has to be searched.
#[allow(clippy::too_many_arguments, clippy::collapsible_if)]
fn visit(path:&mut Path,pattern:&[u8],place:Place,flags:i32,report:&Report,errno:&Errno,found:&mut Matches,stack:&mut Stack)
    ->(r:i32)
    requires old(path).wf(),old(found).wf(),old(stack).wf(pattern@.len() as int),place.at<MAX,
        place.from<=pattern@.len()<usize::MAX
    ensures final(path).wf(),final(found).wf(),final(stack).wf(pattern@.len() as int)
{
    let ghost n=pattern@.len() as int;
    let mark=flags&MARK!=0;
    let escape=flags&NOESC==0;
    let Some((at,from,kind))=prefix(path,place.at,pattern,place.from,place.kind,mark,escape) else {return 0;};
    let mut kind=kind;
    if from==pattern.len() {
        if mark&&(kind==0||kind==10) {
            if let Some(m)=mode(path) {
                kind=if m&0xf000==0x4000 {4} else {8};
            }
        }
        if kind==0&&!there(path) {
            let e=errno.get();
            return if e!=2&&report.stop(path,e) {ABORT} else {0};
        }
        return if append_match(found,path.first(at),mark&&kind==4) {0} else {NOSPACE};
    }
    let Some(dir)=Dir::open(path,at==0) else {
        return if report.stop(path,errno.get()) {ABORT} else {0};
    };
    let old=errno.get();
    let end=component(pattern,from,escape);
    let Some(part)=Pattern::new(super::caller::head(super::caller::tail(pattern,from),end-from)) else {
        dir.close();
        return NOSPACE;
    };
    if stack.push(dir,part,end,at,old,Ghost(n)) {0} else {NOSPACE}
}

/// The next entry of the directory that matches, or the error at its end. A
/// directory need not have an end.
#[verifier::exec_allows_no_decreases_clause]
fn search(path:&mut Path,pattern:&[u8],flags:i32,errno:&mut Errno,frame:&mut Frame)->(r:Next)
    requires old(path).wf(),old(frame).fits(pattern@.len() as int)
    ensures final(path).wf(),final(frame).fits(pattern@.len() as int),final(frame).prev==old(frame).prev,
        r matches Next::Go(p) ==> p.at<MAX && p.from<=pattern@.len()
{
    let more=frame.tail<pattern.len();
    let options=fm(flags);
    loop
        invariant path.wf(),frame.fits(pattern@.len() as int),frame.prev==old(frame).prev
    {
        errno.set(0);
        let Some((kind,name))=frame.dir.read() else {return Next::Error(errno.get());};
        if !descend(more,kind) {continue;}
        let text=name.slice();
        if !super::path::fits(frame.pos,text.len())||!frame.component.matches(&name,options) {continue;}
        let dot=text.len()==1&&text[0]==46||text.len()==2&&text[0]==46&&text[1]==46;
        if flags&super::PERIOD!=0&&more&&dot&&!keep(flags,more,dot,frame.component.matches(&name,options|4)) {continue;}
        if let Some(at)=path.write(frame.pos,text,false) {
            return Next::Go(Place{at,from:frame.tail,kind});
        }
    }
}

/// Append everything that matches the pattern from `from` on behind the first `at`
/// characters of the path. The result is zero or an error.
#[verifier::exec_allows_no_decreases_clause]
pub fn walk(path:&mut Path,at:usize,pattern:&[u8],from:usize,flags:i32,report:&Report,found:&mut Matches)->(r:i32)
    requires old(path).wf(),old(found).wf(),at<MAX,from<=pattern@.len()<usize::MAX
    ensures final(path).wf(),final(found).wf()
{
    let ghost n=pattern@.len() as int;
    let mut stack=Stack::new(Ghost(n));
    let mut errno=Errno::for_this_thread();
    let mut code=visit(path,pattern,Place{at,from,kind:0},flags,report,&errno,found,&mut stack);
    while code==0&&!stack.empty(Ghost(n))
        invariant path.wf(),found.wf(),stack.wf(n),n==pattern@.len()<usize::MAX
    {
        match search(path,pattern,flags,&mut errno,stack.top(Ghost(n))) {
            Next::Go(place)=>{code=visit(path,pattern,place,flags,report,&errno,found,&mut stack);}
            Next::Error(e)=>{
                let old=stack.pop(Ghost(n));
                if e!=0&&report.stop(path,e) {code=ABORT;} else {errno.set(old);}
            }
        }
    }
    while !stack.empty(Ghost(n))
        invariant stack.wf(n)
        decreases stack.depth()
    {
        let _=stack.pop(Ghost(n));
    }
    code
}
}
