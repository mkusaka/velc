//! Exact ASCII C descriptor dictionary, independent of the active locale.
use vstd::prelude::*;
pub const CLASS: [(&[u8], usize); 12] = [
    (b"alnum", 1),
    (b"alpha", 2),
    (b"blank", 3),
    (b"cntrl", 4),
    (b"digit", 5),
    (b"graph", 6),
    (b"lower", 7),
    (b"print", 8),
    (b"punct", 9),
    (b"space", 10),
    (b"upper", 11),
    (b"xdigit", 12),
];
pub const TRANS: [(&[u8], usize); 2] = [(b"toupper", 1), (b"tolower", 2)];

verus! {
fn same(a:&[u8],b:&[u8])->(ok:bool)
    ensures ok==(a@ =~= b@),
{
    let n=a.len();
    if n!=b.len(){return false;}
    let mut i=0;
    while i<n
        invariant a.len()==b.len(),n==a.len(),i<=n,forall|j:int|0<=j<i ==> a@[j]==#[trigger] b@[j],
        decreases n-i
    {
        let (Some(x),Some(y))=(a.get(i),b.get(i))else{proof{assert(false);}return false;};
        if *x!=*y{return false;}
        i+=1;
    }
    proof{assert(a@ =~= b@);}
    true
}
pub fn first(t:&[(&[u8],usize)],name:&[u8])->(r:Option<usize>)
    ensures match r {
       Some(i)=>i<t.len() && (t@[i as int].0@ =~= name@)
          && forall|j:int|0<=j<i ==> !((#[trigger] t@[j]).0@ =~= name@),
       None=>forall|j:int|0<=j<t.len() ==> !((#[trigger] t@[j]).0@ =~= name@),
    },
{
    let mut i=0;
    while i<t.len()
        invariant i<=t.len(),forall|j:int|0<=j<i ==> !((#[trigger] t@[j]).0@ =~= name@),
        decreases t.len()-i
    {
        let Some(row)=t.get(i)else{proof{assert(false);}return None;};
        if same(row.0,name){return Some(i);}
        i+=1;
    }
    None
}
pub fn value(t:&[(&[u8],usize)],name:&[u8])->(r:usize)
    ensures
        (!(exists|j:int|0<=j<t.len() && ((#[trigger] t@[j]).0@ =~= name@))) ==> r==0,
        forall|j:int|0<=j<t.len() && ((#[trigger] t@[j]).0@ =~= name@)
          && (forall|k:int|0<=k<j ==> !((#[trigger] t@[k]).0@ =~= name@))
          ==> r==t@[j].1,
{
    if let Some(i)=first(t,name){
        let Some(row)=t.get(i)else{proof{assert(false);}return 0;};
        proof {
            assert forall|j:int|0<=j<t.len() && ((#[trigger] t@[j]).0@ =~= name@)
              && (forall|k:int|0<=k<j ==> !((#[trigger] t@[k]).0@ =~= name@))
              implies row.1==t@[j].1 by {
                if j<i {assert(!(t@[j].0@ =~= name@));}
                if i<j {assert(!(t@[i as int].0@ =~= name@));}
                assert(j==i);
            }
        }
        row.1
    }else{0}
}
}
