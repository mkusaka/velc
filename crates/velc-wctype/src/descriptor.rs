//! Exact ASCII C descriptor dictionary, independent of the active locale.
use velc_base::caller::Text;
use vstd::prelude::*;
verus! {
#[inline(always)]
pub open spec fn names(class: bool) -> Seq<Seq<u8>> {
    if class {
        seq![b"alnum"@, b"alpha"@, b"blank"@, b"cntrl"@, b"digit"@, b"graph"@,
            b"lower"@, b"print"@, b"punct"@, b"space"@, b"upper"@, b"xdigit"@]
    } else {
        seq![b"toupper"@, b"tolower"@]
    }
}

#[inline(always)]
pub open spec fn dictionary(t: Seq<(&[u8], usize)>, class: bool) -> bool {
    let keys = names(class);
    &&& t.len() == keys.len()
    &&& forall |i: int| 0 <= i < keys.len() ==> (#[trigger] t[i]).0@ == keys[i] && t[i].1 == i + 1
}

#[inline(always)]
pub open spec fn named_result(name: Seq<u8>, class: bool, r: usize) -> bool {
    let keys = names(class);
    if r == 0 {
        forall |i: int| 0 <= i < keys.len() ==> !(name =~= #[trigger] keys[i])
    } else {
        r <= keys.len() && name =~= keys[r as int - 1]
    }
}
#[allow(unused_braces)]
pub exec const CLASS: [(&[u8], usize); 12]
    ensures dictionary(CLASS@, true),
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
    ensures dictionary(TRANS@, false),
{ [(b"toupper", 1), (b"tolower", 2)] }

#[inline(always)]
pub open spec fn hit(t: Seq<(&[u8], usize)>, name: Seq<u8>, r: usize, i: int) -> bool {
    &&& 0 <= i < t.len()
    &&& t[i].0@ =~= name && r == t[i].1
    &&& forall |j: int| 0 <= j < i ==> !((#[trigger] t[j]).0@ =~= name)
}

#[inline(always)]
pub open spec fn answer(t: Seq<(&[u8], usize)>, name: Seq<u8>, r: usize) -> bool {
    ||| r == 0 && (forall |j: int| 0 <= j < t.len() ==> !((#[trigger] t[j]).0@ =~= name))
    ||| exists |i: int| #[trigger] hit(t, name, r, i)
}

pub proof fn named_answer(t: Seq<(&[u8], usize)>, name: Seq<u8>, class: bool, r: usize)
    requires dictionary(t, class), answer(t, name, r),
    ensures named_result(name, class, r),
{
    if exists |i: int| #[trigger] hit(t, name, r, i) {
        let i = choose |i: int| #[trigger] hit(t, name, r, i);
        assert(t[i].1 == i + 1);
    } else {
        let keys = names(class);
        assert forall |i: int| 0 <= i < keys.len() implies !(name =~= #[trigger] keys[i]) by {
            assert(t[i].0@ == keys[i]);
        }
    }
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
        assert(hit(t@, name, row.1, i as int));
        row.1
    }else{0}
}
}
