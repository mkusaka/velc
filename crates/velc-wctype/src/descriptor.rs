//! Exact ASCII C descriptor dictionary, independent of the active locale.
use velc_base::caller::Text;
use vstd::prelude::*;
verus! {
#[inline(always)]
pub open spec fn classes(t: Seq<(&[u8], usize)>) -> bool {
    &&& t.len() == 12
    &&& t[0].0@ == b"alnum"@ && t[0].1 == 1
    &&& t[1].0@ == b"alpha"@ && t[1].1 == 2
    &&& t[2].0@ == b"blank"@ && t[2].1 == 3
    &&& t[3].0@ == b"cntrl"@ && t[3].1 == 4
    &&& t[4].0@ == b"digit"@ && t[4].1 == 5
    &&& t[5].0@ == b"graph"@ && t[5].1 == 6
    &&& t[6].0@ == b"lower"@ && t[6].1 == 7
    &&& t[7].0@ == b"print"@ && t[7].1 == 8
    &&& t[8].0@ == b"punct"@ && t[8].1 == 9
    &&& t[9].0@ == b"space"@ && t[9].1 == 10
    &&& t[10].0@ == b"upper"@ && t[10].1 == 11
    &&& t[11].0@ == b"xdigit"@ && t[11].1 == 12
}
#[inline(always)]
pub open spec fn transforms(t: Seq<(&[u8], usize)>) -> bool {
    &&& t.len() == 2
    &&& t[0].0@ == b"toupper"@ && t[0].1 == 1
    &&& t[1].0@ == b"tolower"@ && t[1].1 == 2
}
#[allow(unused_braces)]
pub exec const CLASS: [(&[u8], usize); 12]
    ensures classes(CLASS@),
{ [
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
] }
#[allow(unused_braces)]
pub exec const TRANS: [(&[u8], usize); 2]
    ensures transforms(TRANS@),
{ [(b"toupper", 1), (b"tolower", 2)] }

#[inline(always)]
pub open spec fn answer(t: Seq<(&[u8], usize)>, name: Seq<u8>, r: usize) -> bool {
    &&& (!(exists|j:int| 0 <= j < t.len() && ((#[trigger] t[j]).0@ =~= name))) ==> r == 0
    &&& forall|j:int| 0 <= j < t.len() && ((#[trigger] t[j]).0@ =~= name)
        && (forall|k:int| 0 <= k < j ==> !((#[trigger] t[k]).0@ =~= name)) ==> r == t[j].1
}
fn same(a:&[u8],b:&Text<'_,u8>,n:usize)->(ok:bool)
    requires n == b.rest().len(),
    ensures ok==(a@ =~= b.rest()),
{
    if a.len()!=n{return false;}
    let mut i=0;
    while i<n
        invariant n==b.rest().len(),n==a.len(),i<=n,forall|j:int|0<=j<i ==> a@[j]==#[trigger] b.rest()[j],
        decreases n-i
    {
        let Some(x)=a.get(i)else{proof{assert(false);}return false;};
        if *x!=b.char_at(i){return false;}
        i+=1;
    }
    proof{assert(a@ =~= b.rest());}
    true
}
pub fn first(t:&[(&[u8],usize)],name:&Text<'_,u8>)->(r:Option<usize>)
    ensures match r {
       Some(i)=>i<t.len() && (t@[i as int].0@ =~= name.rest())
          && forall|j:int|0<=j<i ==> !((#[trigger] t@[j]).0@ =~= name.rest()),
       None=>forall|j:int|0<=j<t.len() ==> !((#[trigger] t@[j]).0@ =~= name.rest()),
    },
{
    let n=name.byte_len();
    let mut i=0;
    while i<t.len()
        invariant n==name.rest().len(),i<=t.len(),forall|j:int|0<=j<i ==> !((#[trigger] t@[j]).0@ =~= name.rest()),
        decreases t.len()-i
    {
        let Some(row)=t.get(i)else{proof{assert(false);}return None;};
        if same(row.0,name,n){return Some(i);}
        i+=1;
    }
    None
}
pub fn value(t:&[(&[u8],usize)],text:&Text<'_,u8>)->(r:usize)
    ensures answer(t@, text.rest(), r),
{
    let ghost name = text.rest();
    if let Some(i)=first(t,text){
        let Some(row)=t.get(i)else{proof{assert(false);}return 0;};
        proof {
            assert forall|j:int|0<=j<t.len() && ((#[trigger] t@[j]).0@ =~= name)
              && (forall|k:int|0<=k<j ==> !((#[trigger] t@[k]).0@ =~= name))
              implies row.1==t@[j].1 by {
                if j<i {assert(!(t@[j].0@ =~= name));}
                if i<j {assert(!(t@[i as int].0@ =~= name));}
                assert(j==i);
            }
        }
        row.1
    }else{0}
}
}
