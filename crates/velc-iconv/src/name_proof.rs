//! Verified lookup for the currently shipped iconv name aliases.
use vstd::prelude::*;
verus! {
pub open spec fn significant(x:u8)->bool {
    97<=(x|32u8)<=123 || 48<=x<=58
}
fn take_term(x:u8)->(r:bool)
    ensures r==significant(x),
{
    let d=x|32;
    (b'a'..=b'{').contains(&d)||(b'0'..=b':').contains(&x)
}
pub open spec fn spelling(s:Seq<u8>,p:Seq<u8>)->bool
    decreases s.len(),
{
    if p.len()==0 {s.len()==0}
    else if s.len()==0 {false}
    else if significant(s[0]) {
        (s[0]|32u8)==p[0]&&spelling(s.drop_first(),p.drop_first())
    }else{spelling(s.drop_first(),p)}
}
pub fn fuzzy(s:&[u8],p:&[u8])->(r:bool)
    ensures r==spelling(s@,p@),
{
    let (mut i,mut j)=(0,0);
    proof{assert(s@.skip(0) =~= s@);assert(p@.skip(0) =~= p@);}
    loop
        invariant i<=s.len(),j<=p.len(),
            spelling(s@,p@)==spelling(s@.skip(i as int),p@.skip(j as int)),
        decreases s.len()-i
    {
        if j==p.len(){return i==s.len();}
        if i==s.len(){return false;}
        let (Some(&a),Some(&b))=(s.get(i),p.get(j)) else{proof{assert(false);}return false;};
        let keep=take_term(a);
        proof {
            let sv=s@.skip(i as int);
            let pv=p@.skip(j as int);
            reveal_with_fuel(spelling,2);
            assert(sv[0]==a&&pv[0]==b);
            assert(sv.drop_first() =~= s@.skip(i as int+1));
            assert(pv.drop_first() =~= p@.skip(j as int+1));
        }
        if keep{
            if (a|32)!=b{return false;}
            j+=1;
        }
        i+=1;
    }
}
pub fn alias(t:&[(&[u8],u8)],name:&[u8])->(r:Option<usize>)
    ensures match r {
       Some(i)=>i<t.len() && spelling(name@,t@[i as int].0@)
         && forall|j:int|0<=j<i ==> !spelling(name@,(#[trigger] t@[j]).0@),
       None=>forall|j:int|0<=j<t.len() ==> !spelling(name@,(#[trigger] t@[j]).0@),
    },
{
    let mut i=0;
    while i<t.len()
        invariant i<=t.len(),forall|j:int|0<=j<i ==> !spelling(name@,(#[trigger] t@[j]).0@),
        decreases t.len()-i
    {
        let Some(row)=t.get(i)else{proof{assert(false);}return None;};
        if fuzzy(name,row.0){return Some(i);}
        i+=1;
    }
    None
}
pub fn canonical(t:&[(&[u8],u8)],name:&[u8])->(r:Option<u8>)
    ensures
       r.is_some()==(exists|i:int|0<=i<t.len() && spelling(name@,(#[trigger] t@[i]).0@)),
       forall|i:int|0<=i<t.len() && spelling(name@,(#[trigger] t@[i]).0@)
         && (forall|j:int|0<=j<i ==> !spelling(name@,(#[trigger] t@[j]).0@))
         ==> r==Some(t@[i].1),
{
    if let Some(i)=alias(t,name) {
        let Some(row)=t.get(i)else{proof{assert(false);}return None;};
        proof {
            assert(exists|j:int|0<=j<t.len() && spelling(name@,(#[trigger] t@[j]).0@)) by {let j=i as int;};
            assert forall|j:int|0<=j<t.len() && spelling(name@,(#[trigger] t@[j]).0@)
              && (forall|k:int|0<=k<j ==> !spelling(name@,(#[trigger] t@[k]).0@))
              implies row.1==t@[j].1 by {
                if j<i {assert(!spelling(name@,t@[j].0@));}
                if i<j {assert(!spelling(name@,t@[i as int].0@));}
                assert(j==i);
            }
        }
        Some(row.1)
    }else{None}
}
pub fn packed(from:u8,to:u8)->(r:usize)
    ensures r as int==1+256*from as int+2*to as int, r%2==1, r<65536+256,
{
    let code=1+256*(from as usize)+2*(to as usize);
    assert(code%2==1) by(bit_vector) requires code==1+256*(from as usize)+2*(to as usize);
    code
}
pub fn close_kind(code:usize)->(r:u8)
    ensures r==if code==0||code==usize::MAX {0u8}else if code%2==0{1u8}else{2u8},
{
    if code==0||code==usize::MAX{return 0;}
    let tail=code&1;
    assert(tail==code%2) by(bit_vector) requires tail==code&1;
    if tail==0{1}else{2}
}
}
