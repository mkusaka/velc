use vstd::prelude::*;
verus! {
pub struct Name{pub len:usize,pub eq:bool}
pub closed spec fn valid(s:Seq<u8>)->bool {
    &&& 0<s.len()<=isize::MAX
    &&& s[s.len()-1]==0
    &&& forall |i:int| 0<=i<s.len()-1 ==> #[trigger] s[i]!=0
}
pub open spec fn result(s:Seq<u8>,n:usize,eq:bool)->bool {
    &&& n<s.len()
    &&& s[n as int]==(if eq { b'=' } else { 0 })
    &&& forall |i:int| 0<=i<n ==> #[trigger] s[i]!=b'=' && s[i]!=0
}
#[verifier::external_body]
#[inline(always)]
unsafe fn byte(p:*const u8,i:usize,Ghost(s):Ghost<Seq<u8>>)->(r:u8)
    requires i<s.len(),s.len()<=isize::MAX
    ensures r==s[i as int]
{
    unsafe{p.add(i).read_volatile()}
}
pub unsafe fn name(p:*const u8,Ghost(s):Ghost<Seq<u8>>)->(r:Name)
    requires valid(s)
    ensures result(s,r.len,r.eq)
{
    let mut i=0;
    loop invariant valid(s),i<s.len(),
        forall |j:int| 0<=j<i ==> #[trigger] s[j]!=b'=' && s[j]!=0
        decreases s.len()-i
    {
        let b=unsafe{byte(p,i,Ghost(s))};
        if b==b'=' || b==0{return Name{len:i,eq:b==b'='};}
        i+=1;
    }
}
pub unsafe fn length(p:*const u8,Ghost(s):Ghost<Seq<u8>>)->(r:usize)
    requires valid(s)
    ensures r as int+1==s.len()
{
    let mut i=0;
    loop invariant valid(s),i<s.len()
        decreases s.len()-i
    {
        let b=unsafe{byte(p,i,Ghost(s))};
        if b==0{return i;}
        i+=1;
    }
}
pub open spec fn equal_key(rec:Seq<u8>,key:Seq<u8>,n:usize)->bool {
    &&& n<rec.len() && rec[n as int]==b'='
    &&& forall |j:int| 0<=j<n ==> #[trigger] rec[j]==key[j]
}
pub unsafe fn matches(p:*const u8,k:*const u8,n:usize,Ghost(s):Ghost<Seq<u8>>,Ghost(t):Ghost<Seq<u8>>)->(r:bool)
    requires valid(s),valid(t),n<t.len(),n>0,
        forall |j:int| 0<=j<n ==> #[trigger] t[j]!=0
    ensures r==equal_key(s,t,n)
{
    let mut i=0;
    loop invariant valid(s), valid(t),n<t.len(),n>0,
        forall |j:int| 0<=j<n ==> #[trigger] t[j]!=0,
        i<=n,i<s.len(),
        forall |j:int| 0<=j<i ==> #[trigger] s[j]==t[j]
        decreases n-i
    {
        let a=unsafe{byte(p,i,Ghost(s))};
        if i==n{return a==b'=';}
        let b=unsafe{byte(k,i,Ghost(t))};
        if a!=b {return false;}
        i+=1;
    }
}
pub fn inside(start:usize,len:usize,p:usize)->(r:bool)
    ensures r==(start<=p && (p as int)-(start as int)<len)
{p>=start && p-start<len}
pub fn keep(hit:Option<usize>,overwrite:i32)->(r:bool)
    ensures r==(hit.is_some() && overwrite==0)
{hit.is_some() && overwrite==0}
pub fn retain(read:usize,write:usize,found:bool)->(r:(usize,bool))
    requires write<=read,read<usize::MAX
    ensures r.0<=read+1,
       found ==> r.0==write && !r.1,
       !found ==> r.0==write+1 && r.1
{ let _=read; if found{(write,false)}else{(write+1,true)} }
#[allow(clippy::question_mark)]
pub fn allocation(name:usize,value:usize,header:usize)->(r:Option<usize>)
    ensures r.is_some() == ((name as int)+value+header+2<=isize::MAX),
      r.is_some() ==> (r.unwrap() as int)==(name as int)+value+header+2
{
    let Some(x)=name.checked_add(value) else{return None;};
    let Some(y)=x.checked_add(2) else{return None;};
    let Some(z)=y.checked_add(header) else{return None;};
    if z>isize::MAX as usize {None}else{Some(z)}
}
#[allow(clippy::question_mark)]
pub fn append_size(n:usize)->(r:Option<usize>)
    ensures r.is_some() == (((n as int)+2)*8<=isize::MAX),
      r.is_some() ==> r.unwrap() as int==((n as int)+2)*8
{
    let Some(x)=n.checked_add(2) else{return None;};
    let Some(y)=x.checked_mul(8) else{return None;};
    if y>isize::MAX as usize{None}else{Some(y)}
}
pub type Records=Seq<(*mut u8,Seq<u8>)>;

pub open spec fn valid_vector(e:Records)->bool {
    &&& (e.len()+1)*8<=isize::MAX
    &&& forall |i:int| 0<=i<e.len() ==>
        (#[trigger] e[i]).0 as usize!=0 && valid(e[i].1)
}
pub open spec fn valid_key(k:Seq<u8>,n:usize)->bool {
    &&& valid(k)
    &&& 0<n<k.len()
    &&& forall |i:int| 0<=i<n ==> #[trigger] k[i]!=0
}

#[verifier::external_body]
#[inline(always)]
unsafe fn record(e:*mut *mut u8,i:usize,Ghost(v):Ghost<Records>)->(r:*mut u8)
    requires valid_vector(v), i<=v.len()
    ensures i<v.len() ==> r==v[i as int].0, i==v.len() ==> r as usize==0
{
    unsafe{e.add(i).read()}
}
#[allow(dead_code)]
tracked struct Slots {ghost cells:Seq<*mut u8>}
#[verifier::external_body]
#[inline(always)]
unsafe fn attach(e:*mut *mut u8,Ghost(v):Ghost<Records>)->(r:Tracked<Slots>)
    requires valid_vector(v),e as usize!=0
    ensures r@.cells.len()==v.len()+1,
        r@.cells[v.len() as int] as usize==0,
        forall |i:int| 0<=i<v.len() ==> (#[trigger] r@.cells[i])==v[i].0
{
    let _=e;
    Tracked::assume_new()
}
#[verifier::external_body]
#[inline(always)]
unsafe fn read_cell(e:*mut *mut u8,i:usize,Tracked(slots):Tracked<&Slots>)->(r:*mut u8)
    requires i<slots.cells.len()
    ensures r==slots.cells[i as int]
{
    unsafe{e.add(i).read()}
}
#[verifier::external_body]
#[inline(always)]
unsafe fn write_cell(e:*mut *mut u8,i:usize,p:*mut u8,Tracked(slots):Tracked<&mut Slots>)
    requires i<old(slots).cells.len()
    ensures final(slots).cells==old(slots).cells.update(i as int,p)
{
    unsafe{e.add(i).write(p)}
}
pub open spec fn no_match(v:Records,k:Seq<u8>,n:usize,i:int)->bool {
    forall |j:int| 0<=j<i ==> !equal_key((#[trigger] v[j]).1,k,n)
}
pub unsafe fn vector_len(e:*mut *mut u8,Ghost(v):Ghost<Records>)->(r:usize)
    requires valid_vector(v), e as usize==0 ==> v.len()==0
    ensures r==v.len()
{
    if e as usize==0{return 0;}
    let mut i=0;
    loop
       invariant valid_vector(v),i<=v.len()
       decreases v.len()-i
    {
        let r=unsafe{record(e,i,Ghost(v))};
        if r as usize==0 {
            proof {if i<v.len(){assert(v[i as int].0 as usize!=0);} }
            return i;
        }
        i+=1;
    }
}
pub unsafe fn first(e:*mut *mut u8,p:*const u8,n:usize,
    Ghost(v):Ghost<Records>,Ghost(k):Ghost<Seq<u8>>)->(r:Option<usize>)
    requires valid_vector(v),valid_key(k,n), e as usize==0 ==>v.len()==0
    ensures
      r.is_some() ==> r.unwrap()<v.len() && equal_key(v[r.unwrap() as int].1,k,n)
            && no_match(v,k,n,r.unwrap() as int),
      r.is_none() ==> no_match(v,k,n,v.len() as int)
{
    if e as usize==0{return None;}
    let mut i=0;
    loop
      invariant valid_vector(v),valid_key(k,n),i<=v.len(),no_match(v,k,n,i as int)
      decreases v.len()-i
    {
        let p1=unsafe{record(e,i,Ghost(v))};
        if p1 as usize==0 {
            proof {if i<v.len(){assert(v[i as int].0 as usize!=0);} }
            return None;
        }
        proof {assert(i<v.len());assert(valid(v[i as int].1));}
        if unsafe{matches(p1,p,n,Ghost(v[i as int].1),Ghost(k))} {
            return Some(i)
        }
        proof {assert(no_match(v,k,n,i+1));}
        i+=1;
    }
}
pub open spec fn retained(v:Records,k:Seq<u8>,n:usize,i:int)->Seq<*mut u8>
    decreases i
{
    if i<=0 {Seq::empty()}
    else if equal_key(v[i-1].1,k,n){retained(v,k,n,i-1)}
    else{retained(v,k,n,i-1).push(v[i-1].0)}
}
pub unsafe fn compact(e:*mut *mut u8,key:*const u8,n:usize,
    Ghost(v):Ghost<Records>,Ghost(k):Ghost<Seq<u8>>)->(r:usize)
    requires valid_vector(v),valid_key(k,n),e as usize==0 ==> v.len()==0
    ensures r==retained(v,k,n,v.len() as int).len()
{
    if e as usize==0{return 0;}
    let Tracked(mut slots)=unsafe{attach(e,Ghost(v))};
    let mut i=0usize;
    let mut w=0usize;
    let ghost mut prefix:Seq<*mut u8>=Seq::empty();
    loop
       invariant valid_vector(v),valid_key(k,n),w<=i<=v.len(),
                 prefix==retained(v,k,n,i as int),prefix.len()==w,
                 slots.cells.len()==v.len()+1,
                 slots.cells[v.len() as int] as usize==0,
                 forall |j:int| 0<=j<w ==> (#[trigger] slots.cells[j])==prefix[j],
                 forall |j:int| i<=j<v.len() ==> (#[trigger] slots.cells[j])==v[j].0
       decreases v.len()-i
    {
        let current=unsafe{read_cell(e,i,Tracked(&slots))};
        if current as usize==0 {
            proof {if i<v.len(){assert(v[i as int].0 as usize!=0);} }
            if w<i {unsafe{write_cell(e,w,core::ptr::null_mut(),Tracked(&mut slots));}}
            proof {
                assert(slots.cells[w as int] as usize==0);
                assert(slots.cells.subrange(0,w as int)=~=retained(v,k,n,v.len() as int));
            }
            return w;
        }
        proof {assert(i<v.len());assert(valid(v[i as int].1));}
        let found=unsafe{matches(current,key,n,Ghost(v[i as int].1),Ghost(k))};
        let (next,write)=retain(i,w,found);
        if write {
            if w<i {unsafe{write_cell(e,w,current,Tracked(&mut slots));}}
            proof{prefix=prefix.push(current);}
        }
        proof{
            assert(prefix==retained(v,k,n,(i as int)+1));
            assert(forall |j:int| 0<=j<next ==> (#[trigger] slots.cells[j])==prefix[j]);
        }
        i+=1;
        w=next;
    }
}
pub open spec fn no_live(v:Records,start:usize,len:usize,n:int)->bool {
    forall |j:int| 0<=j<n ==> {
       let address=(#[trigger] v[j]).0 as usize;
       !(start<=address && (address as int)-(start as int)<len)
    }
}
pub unsafe fn live(e:*mut *mut u8,n:usize,start:usize,len:usize,
    Ghost(v):Ghost<Records>)->(r:bool)
    requires valid_vector(v),n==v.len(),e as usize==0 ==> v.len()==0
    ensures r == !no_live(v,start,len,n as int)
{
    let mut i=0usize;
    while i<n
      invariant valid_vector(v),n==v.len(),i<=n,no_live(v,start,len,i as int)
      decreases n-i
    {
        let p=unsafe{record(e,i,Ghost(v))};
        if inside(start,len,p as usize) {
            proof{assert(!no_live(v,start,len,n as int));}
            return true;
        }
        proof{assert(no_live(v,start,len,i+1));}
        i+=1;
    }
    false
}

pub unsafe fn replace_entry(e:*mut *mut u8,i:usize,p:*mut u8,
    Ghost(v):Ghost<Records>)->(r:usize)
    requires valid_vector(v),i<v.len(),e as usize!=0,p as usize!=0
    ensures r==i
{
    let Tracked(mut slots)=unsafe{attach(e,Ghost(v))};
    let ghost before=slots.cells;
    unsafe{write_cell(e,i,p,Tracked(&mut slots));}
    proof{
        assert(slots.cells[i as int]==p);
        assert(forall |j:int| 0<=j<slots.cells.len() && j!=i ==>
            (#[trigger] slots.cells[j])==before[j]);
        assert(slots.cells[v.len() as int] as usize==0);
    }
    i
}

#[allow(dead_code)]
tracked struct Reserved {ghost cells:Seq<Option<*mut u8>>}
#[verifier::external_body]
#[inline(always)]
unsafe fn associate_capacity(fresh:*mut *mut u8,same:bool,Ghost(v):Ghost<Records>)->(r:Tracked<Reserved>)
    requires valid_vector(v),fresh as usize!=0,(v.len()+2)*8<=isize::MAX
    ensures r@.cells.len()==v.len()+2,
        same ==> forall |i:int|0<=i<v.len() ==> (#[trigger] r@.cells[i])==Some(v[i].0)
{
    let _=(fresh,same);
    Tracked::assume_new()
}

#[verifier::external_body]
#[inline(always)]
unsafe fn copy_slots(e:*mut *mut u8,fresh:*mut *mut u8,n:usize,
    Ghost(v):Ghost<Records>,Tracked(slots):Tracked<&mut Reserved>)
    requires valid_vector(v),n==v.len(),n<=old(slots).cells.len(),n>0
    ensures final(slots).cells.len()==old(slots).cells.len(),
        forall |i:int|0<=i<n ==> (#[trigger] final(slots).cells[i])==Some(v[i].0),
        forall |i:int|n<=i<old(slots).cells.len() ==>
           (#[trigger] final(slots).cells[i])==old(slots).cells[i]
{
    unsafe{core::ptr::copy_nonoverlapping(e,fresh,n)}
}

#[verifier::external_body]
#[inline(always)]
unsafe fn write_reserved(fresh:*mut *mut u8,i:usize,p:*mut u8,
    Tracked(slots):Tracked<&mut Reserved>)
    requires i<old(slots).cells.len()
    ensures final(slots).cells==old(slots).cells.update(i as int,Some(p))
{
    unsafe{fresh.add(i).write(p)}
}

// Invoked only after malloc/realloc succeeds. A successful realloc has
// retained the existing prefix; a separately allocated vector has not.
pub unsafe fn prepare_append(e:*mut *mut u8,fresh:*mut *mut u8,n:usize,p:*mut u8,
    grows_same:bool,Ghost(v):Ghost<Records>)->(r:usize)
    requires valid_vector(v),n==v.len(),(v.len()+2)*8<=isize::MAX,
        fresh as usize!=0,p as usize!=0
    ensures r==n+1
{
    let Tracked(mut slots)=unsafe{associate_capacity(fresh,grows_same,Ghost(v))};
    if !grows_same && n!=0{
        unsafe{copy_slots(e,fresh,n,Ghost(v),Tracked(&mut slots));}
    }
    unsafe{
        write_reserved(fresh,n,p,Tracked(&mut slots));
        write_reserved(fresh,n+1,core::ptr::null_mut(),Tracked(&mut slots));
    }
    proof{
        assert(forall |i:int|0<=i<n ==> (#[trigger] slots.cells[i])==Some(v[i].0));
        assert(slots.cells[n as int]==Some(p));
        assert(slots.cells[(n as int)+1].is_some());
        assert(slots.cells[(n as int)+1].unwrap() as usize==0);
    }
    n+1
}
}
