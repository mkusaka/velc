// Bounded native TZif 1/2/3/4 (RFC 9636), with leap corrections explicitly unsupported.
use vstd::prelude::*;

verus! {
pub const MAX_BYTES:usize=131072;
#[derive(Clone,Copy)]
pub struct Layout {
    pub events:usize,
    pub kinds:usize,
    pub chars:usize,
    pub time0:usize,
    pub ids0:usize,
    pub type0:usize,
    pub char0:usize,
    pub end:usize,
    pub width:usize,
    pub version:u8,
}
#[derive(Clone,Copy)]
pub struct TypeInfo {pub east:i64,pub dst:bool,pub abbr:usize}

pub open spec fn layout_at(b:&[u8], l:Layout)->bool {
    &&& b.len()<=MAX_BYTES
    &&& (l.width==4||l.width==8)
    &&& l.events<=MAX_BYTES
    &&& 1<=l.kinds<=256
    &&& 1<=l.chars<=MAX_BYTES
    &&& l.time0 as int+l.events as int*l.width as int==l.ids0
    &&& l.ids0<=b.len()
    &&& l.ids0 as int+l.events as int==l.type0
    &&& l.type0 as int+l.kinds as int*6==l.char0
    &&& l.char0 as int+l.chars as int<=l.end<=b.len()
}
pub open spec fn be_spec(b:Seq<u8>,i:int,n:nat)->int decreases n {
    if n==0 {0} else {be_spec(b,i,(n-1) as nat)*256+b[i+n-1] as int}
}
fn capacity(n:usize)->(r:u64)
    requires n<=7,
    ensures r==cap_spec(n as int),
{
    if n==0 {0} else if n==1 {255} else if n==2 {65535} else if n==3 {16777215}
    else if n==4 {4294967295} else if n==5 {1099511627775}
    else if n==6 {281474976710655} else {72057594037927935}
}
spec fn cap_spec(n:int)->int {
    if n==0 {0} else if n==1 {255} else if n==2 {65535} else if n==3 {16777215}
    else if n==4 {4294967295} else if n==5 {1099511627775}
    else if n==6 {281474976710655} else if n==7 {72057594037927935} else {18446744073709551615}
}
fn read_be(b:&[u8],offset:usize,n:usize)->(r:u64)
    requires 1<=n<=8, offset as int+n<=b.len(),
    ensures r==be_spec(b@,offset as int,n as nat), r<=cap_spec(n as int),
{
    // Checked offsets are retained in compiled code independently of verifier erasure.
    let mut acc=0u64;
    let mut i=0usize;
    while i<n
        invariant i<=n,1<=n<=8,offset as int+n<=b.len(),
          acc<=cap_spec(i as int),acc==be_spec(b@,offset as int,i as nat),
        decreases n-i,
    {
        let byte=if offset+i<b.len(){b[offset+i]}else{0};
        proof {
            assert(cap_spec(i as int+1)==cap_spec(i as int)*256+255);
            reveal_with_fuel(be_spec,2);
        }
        acc=acc*256+byte as u64;
        i+=1;
    }
    r_guard(n,acc)
}
fn r_guard(n:usize,a:u64)->(r:u64)
    requires n<=8,a<=cap_spec(n as int),
    ensures r==a,
{
    // Delete unused capacity helpers from generated code.
    if n<8 {
        let bound=capacity(n);
        if a>bound {return 0;}
    }
    a
}

fn byte(b:&[u8],i:usize)->(v:u8)
    ensures i<b.len() ==> v==b@[i as int],
{
    if i<b.len(){b[i]}else{0}
}

fn block(b:&[u8],p:usize,w:usize)->(o:Option<Layout>)
    requires b.len()<=MAX_BYTES, w==4||w==8,
    ensures match o {Some(l)=> layout_at(b,l) && l.width==w && l.time0 as int==p as int+44,
      None=>true},
{
    if p>b.len() || b.len()-p<44 {return None;}
    if byte(b,p)!=84||byte(b,p+1)!=90||byte(b,p+2)!=105||byte(b,p+3)!=102 {return None;}
    let version=byte(b,p+4);
    if !(version==0||version==49||version==50||version==51||version==52) {return None;}
    let ut=read_be(b,p+20,4) as usize;
    let std=read_be(b,p+24,4) as usize;
    let leaps=read_be(b,p+28,4) as usize;
    let cnt=read_be(b,p+32,4) as usize;
    let kinds=read_be(b,p+36,4) as usize;
    let chars=read_be(b,p+40,4) as usize;
    if leaps!=0 || !(1..=256).contains(&kinds) || !(1..=MAX_BYTES).contains(&chars)
        || cnt>MAX_BYTES || (ut!=0 && ut!=kinds) || (std!=0 && std!=kinds) {return None;}
    let time0=p+44;
    let ids0=time0+cnt*w;
    let type0=ids0+cnt;
    let char0=type0+kinds*6;
    let end=char0+chars+std+ut;
    if end>b.len() {return None;}
    Some(Layout{events:cnt,kinds,chars,time0,ids0,type0,char0,end,width:w,version})
}
pub fn layout(b:&[u8])->(o:Option<Layout>)
    requires b.len()<=MAX_BYTES,
    ensures match o {Some(l)=>layout_at(b,l),None=>true},
{
    let Some(h)=block(b,0,4) else {return None;};
    if h.version==0||h.version==49 {return Some(h);}
    let Some(l)=block(b,h.end,8) else {return None;};
    if l.version!=h.version {return None;}
    Some(l)
}

pub open spec fn as_signed(val:int,w:int)->int {
    if w==4 {if val>=2147483648 {val-4294967296} else {val}}
    else if val>=9223372036854775808 {val-18446744073709551616} else {val}
}
pub open spec fn event_at(b:&[u8],l:Layout,k:int)->int {
    as_signed(be_spec(b@,l.time0 as int+k*l.width as int,l.width as nat),l.width as int)
}
pub fn time_at(b:&[u8],l:Layout,k:usize)->(o:i64)
    requires layout_at(b,l), k<l.events,
    ensures o==event_at(b,l,k as int),
{
    if l.width==4 {
        assert(l.ids0 as int==l.time0 as int+l.events as int*4) by(nonlinear_arith)
            requires l.ids0 as int==l.time0 as int+l.events as int*l.width as int, l.width==4;
        assert(l.time0 as int+k as int*4+4<=l.ids0);
        let u=read_be(b,l.time0+k*4,4);
        if u>=2147483648 {u as i64-4294967296} else {u as i64}
    } else {
        assert(l.ids0 as int==l.time0 as int+l.events as int*8) by(nonlinear_arith)
            requires l.ids0 as int==l.time0 as int+l.events as int*l.width as int, l.width==8;
        assert(l.time0 as int+k as int*8+8<=l.ids0);
        let u=read_be(b,l.time0+k*8,8);
        if u>=9223372036854775808 {i64::MIN+(u-9223372036854775808) as i64} else {u as i64}
    }
}
pub fn event_kind(b:&[u8],l:Layout,k:usize)->(v:usize)
    requires layout_at(b,l), k<l.events,
    ensures v==b@[l.ids0 as int+k as int],
{
    let p=l.ids0+k;
    if p<b.len(){b[p] as usize}else{0}
}
pub fn kind(b:&[u8],l:Layout,k:usize)->(r:Option<TypeInfo>)
    requires layout_at(b,l), k<l.kinds,
    ensures match r {Some(v)=>-93599<=v.east<=93599 && v.abbr<l.chars,None=>true},
{
    let p=l.type0+k*6;
    let off=read_be(b,p,4) as u32 as i32 as i64;
    if p+5>=b.len() {return None;}
    let dst=byte(b,p+4);
    let a=byte(b,p+5) as usize;
    if !(-93599..=93599).contains(&off) || dst>1 || a>=l.chars {return None;}
    Some(TypeInfo{east:off,dst:dst==1,abbr:a})
}
pub fn abbreviation(b:&[u8],l:Layout,at:usize)->(out:Option<[u8;7]>)
    requires layout_at(b,l),at<l.chars,
    ensures match out {Some(n)=>n@[6]==0,None=>true},
{
    let mut n=[0u8;7];
    let mut i=0usize;
    while i<7
        invariant i<=7,at<l.chars,layout_at(b,l),n@[6]==0,
        decreases 7-i,
    {
        let p=l.char0+at+i;
        if p>=l.char0+l.chars || p>=b.len() {return None;}
        let byte=b[p];
        if byte==0 {return Some(n);}
        if i==6 || !(32..127).contains(&byte) {return None;}
        if i<6 { n[i]=byte; }
        i+=1;
    }
    None
}

pub open spec fn valid_events(b:&[u8],l:Layout)->bool {
    &&& forall|i:int| 0<=i<l.events ==> #[trigger] b@[l.ids0 as int+i] < l.kinds
    &&& forall|i:int,j:int| 0<=i<j<l.events ==> #[trigger] event_at(b,l,i) < #[trigger] event_at(b,l,j)
}
pub fn validate_events(b:&[u8],l:Layout)->(r:bool)
    requires layout_at(b,l),
    ensures r ==> valid_events(b,l),
{
    let mut i=0usize;
    let mut prev=i64::MIN;
    while i<l.events
        invariant layout_at(b,l),i<=l.events,
         forall|j:int| 0<=j<i ==> #[trigger] b@[l.ids0 as int+j]<l.kinds,
         forall|a:int,c:int| 0<=a<c<i ==> #[trigger] event_at(b,l,a)<#[trigger] event_at(b,l,c),
         i>0 ==> prev==event_at(b,l,i as int-1),
        decreases l.events-i,
    {
        let t=time_at(b,l,i);
        if (i>0 && prev>=t)||event_kind(b,l,i)>=l.kinds {return false;}
        proof {
            assert forall|k:int| 0<=k<i implies #[trigger] event_at(b,l,k)<event_at(b,l,i as int) by {
                if k<i as int-1 {assert(event_at(b,l,k)<event_at(b,l,i as int-1));}
            }
        }
        prev=t;i+=1;
    }
    true
}
pub fn upper_bound(b:&[u8],l:Layout,t:i64)->(o:usize)
    requires layout_at(b,l),valid_events(b,l),
    ensures o<=l.events,
        forall|i:int| 0<=i<o ==> #[trigger] event_at(b,l,i)<=t,
        forall|i:int| o<=i<l.events ==> #[trigger] event_at(b,l,i)>t,
{
    let mut a=0usize;
    let mut z=l.events;
    while a<z
        invariant layout_at(b,l),valid_events(b,l),a<=z<=l.events,
          forall|i:int| 0<=i<a ==> #[trigger] event_at(b,l,i)<=t,
          forall|i:int| z<=i<l.events ==> #[trigger] event_at(b,l,i)>t,
        decreases z-a,
    {
        let m=a+(z-a)/2;
        let e=time_at(b,l,m);
        if e<=t {
            proof { assert forall|k:int| 0<=k<=m implies #[trigger] event_at(b,l,k)<=t by {
                if k<m {assert(event_at(b,l,k)<event_at(b,l,m as int));}
            } }
            a=m+1;
        } else {
            proof { assert forall|k:int| m<=k<l.events implies #[trigger] event_at(b,l,k)>t by {
                if m<k {assert(event_at(b,l,m as int)<event_at(b,l,k));}
            } }
            z=m;
        }
    }
    a
}
// The reference local-axis search uses the offset active immediately before
// the candidate transition. Such shifted keys are not generally ordered;
// this proof covers its actual bounded control, not an untrue sorted premise.
pub fn historical_wall_band(b:&[u8],l:Layout,t:i64,first_east:i64)->(o:Option<usize>)
    requires layout_at(b,l),valid_events(b,l),l.events>0,
      -71_000_000_000_000_000<=t<=71_000_000_000_000_000,
      -93599<=first_east<=93599,
    ensures match o {
        Some(i)=>i<=l.events && (i==0 ==> (t as int-first_east as int)<event_at(b,l,0)),
        None=>true
    },
{
    let mut a=0usize;
    let mut n=l.events;
    while n>1
        invariant layout_at(b,l),valid_events(b,l),l.events>0,0<n<=l.events,a as int+n<=l.events,
          -71_000_000_000_000_000<=t<=71_000_000_000_000_000,
        decreases n,
    {
        let m=a+n/2;
        let k=event_kind(b,l,m-1);
        if k>=l.kinds {return None;}
        let Some(ty)=kind(b,l,k)else{return None;};
        if t-ty.east<time_at(b,l,m){n/=2;}
        else {a=m;n-=n/2;}
    }
    if a==0 && t-first_east<time_at(b,l,0){Some(0)}else{Some(a+1)}
}

}
