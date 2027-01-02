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
pub type Alias = ([u8;11],u8,u8);

pub open spec fn spells_alias(name:Seq<u8>,row:Alias)->bool {
    row.1<=11 && spelling(name,row.0@.take(row.1 as int))
}

pub fn fuzzy(s:&[u8],p:&[u8;11],len:usize)->(r:bool)
    requires len<=11,
    ensures r==spelling(s@,p@.take(len as int)),
{
    let ghost expected=p@.take(len as int);
    let (mut i,mut j)=(0,0);
    proof{assert(s@.skip(0) =~= s@);assert(expected.skip(0) =~= expected);}
    loop
        invariant i<=s.len(),j<=len<=11,expected==p@.take(len as int),
            spelling(s@,expected)==spelling(s@.skip(i as int),expected.skip(j as int)),
        decreases s.len()-i
    {
        if j==len{return i==s.len();}
        if i==s.len(){return false;}
        let (Some(&a),Some(&b))=(s.get(i),p.get(j)) else{proof{assert(false);}return false;};
        let keep=take_term(a);
        proof {
            let sv=s@.skip(i as int);
            let pv=expected.skip(j as int);
            reveal_with_fuel(spelling,2);
            assert(expected[j as int]==p@[j as int]);
            assert(sv[0]==a&&pv[0]==b);
            assert(sv.drop_first() =~= s@.skip(i as int+1));
            assert(pv.drop_first() =~= expected.skip(j as int+1));
        }
        if keep{
            if (a|32)!=b{return false;}
            j+=1;
        }
        i+=1;
    }
}
pub fn alias(t:&[Alias],name:&[u8])->(r:Option<usize>)
    ensures match r {
       Some(i)=>i<t.len() && spells_alias(name@,t@[i as int])
         && forall|j:int|0<=j<i ==> !spells_alias(name@,#[trigger] t@[j]),
       None=>forall|j:int|0<=j<t.len() ==> !spells_alias(name@,#[trigger] t@[j]),
    },
{
    let first=if name.is_empty() {None} else {
        let a=name[0];
        if take_term(a) {Some(a|32)} else {None}
    };
    let mut i=0;
    while i<t.len()
        invariant i<=t.len(),forall|j:int|0<=j<i ==> !spells_alias(name@,#[trigger] t@[j]),
            first.is_some() ==> name.len()>0 && significant(name@[0]) && first.unwrap()==(name@[0]|32u8),
        decreases t.len()-i
    {
        let Some(row)=t.get(i)else{proof{assert(false);}return None;};
        let len=row.1 as usize;
        let possible=match first {Some(a)=>row.0[0]==a,None=>true};
        if !possible {
            proof {
                if len<=11 {
                    let prefix=row.0@.take(len as int);
                    reveal_with_fuel(spelling,2);
                    assert(prefix.len()==0 || prefix[0]==row.0@[0]);
                    assert(!spells_alias(name@,*row));
                }
            }
        } else if len<=11 && fuzzy(name,&row.0,len){return Some(i);}
        i+=1;
    }
    None
}
pub fn canonical(t:&[Alias],name:&[u8])->(r:Option<u8>)
    ensures
       r.is_some()==(exists|i:int|0<=i<t.len() && spells_alias(name@,#[trigger] t@[i])),
       forall|i:int|0<=i<t.len() && spells_alias(name@,#[trigger] t@[i])
         && (forall|j:int|0<=j<i ==> !spells_alias(name@,#[trigger] t@[j]))
         ==> r==Some(t@[i].2),
{
    if let Some(i)=alias(t,name) {
        let Some(row)=t.get(i)else{proof{assert(false);}return None;};
        proof {
            assert(exists|j:int|0<=j<t.len() && spells_alias(name@,#[trigger] t@[j])) by {let j=i as int;};
            assert forall|j:int|0<=j<t.len() && spells_alias(name@,#[trigger] t@[j])
              && (forall|k:int|0<=k<j ==> !spells_alias(name@,#[trigger] t@[k]))
              implies row.2==t@[j].2 by {
                if j<i {assert(!spells_alias(name@,t@[j]));}
                if i<j {assert(!spells_alias(name@,t@[i as int]));}
                assert(j==i);
            }
        }
        Some(row.2)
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
