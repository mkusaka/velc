// Bounded native TZif (RFC 9636). Leap corrections are skipped, as in the reference.
use vstd::prelude::*;

verus! {
global layout usize is size == 8, align == 8;

/// No mapping is larger.
pub const MAX_BYTES:usize=0x7fff_ffff_ffff_ffff;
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
    // A count of the header has 32 bits.
    &&& l.events<=0xffff_ffff
    &&& 1<=l.kinds<=256
    &&& 1<=l.chars<=0xffff_ffff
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
    // Check the entire word before decoding its bytes.
    let Some(word)=b.get(offset..offset+n) else {return 0;};
    let mut acc=0u64;
    let mut i=0usize;
    while i<word.len()
        invariant i<=n,1<=n<=8,offset as int+n<=b.len(),
          word@==b@.subrange(offset as int,offset as int+n),word.len()==n,
          acc<=cap_spec(i as int),acc==be_spec(b@,offset as int,i as nat),
        decreases n-i,
    {
        let byte=word[i];
        proof {
            assert(byte==b@[offset as int+i]);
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
    ensures match o {Some(l)=> layout_at(b,l) && l.width==w && l.time0 as int==p as int+44
        && l.version==b@[p as int+4],
      None=>true},
{
    if p>b.len() || b.len()-p<44 {return None;}
    if byte(b,p)!=84||byte(b,p+1)!=90||byte(b,p+2)!=105||byte(b,p+3)!=102 {return None;}
    let version=byte(b,p+4);
    let ut=read_be(b,p+20,4) as usize;
    let std=read_be(b,p+24,4) as usize;
    let leaps=read_be(b,p+28,4) as usize;
    let cnt=read_be(b,p+32,4) as usize;
    let kinds=read_be(b,p+36,4) as usize;
    let chars=read_be(b,p+40,4) as usize;
    if !(1..=256).contains(&kinds) || chars==0 {return None;}
    let time0=p+44;
    let ids0=time0+cnt*w;
    let type0=ids0+cnt;
    let char0=type0+kinds*6;
    let corrections=if w==4 {leaps*8} else {leaps*12};
    let end=char0+chars+corrections+std+ut;
    if end>b.len() {return None;}
    // Every abbreviation ends inside the table.
    if byte(b,char0+(chars-1))!=0 {return None;}
    Some(Layout{events:cnt,kinds,chars,time0,ids0,type0,char0,end,width:w,version})
}
pub fn layout(b:&[u8])->(o:Option<Layout>)
    requires b.len()<=MAX_BYTES,
    // The first part of a newer file is never an answer, also if the second is damaged.
    ensures match o {Some(l)=>layout_at(b,l)
        && (l.width==4 ==> l.time0==44 && (b@[4]==49 || b@[4]==0)),None=>true},
{
    let Some(h)=block(b,0,4) else {return None;};
    if h.version==49 {return Some(h);}
    // The reference always expects the second part here. A file of the first
    // version, whose version byte is zero, does not have one.
    let second=block(b,h.end,8);
    if second.is_none() && h.version==0 {return Some(h);}
    second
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
pub open spec fn kind_valid(b:&[u8],l:Layout,k:int)->bool {
    let p=l.type0 as int+k*6;
    b@[p+4]<=1 && b@[p+5]<l.chars
}

pub open spec fn type_at(b:&[u8],l:Layout,k:int)->Option<TypeInfo> {
    let p=l.type0 as int+k*6;
    if 0<=k<l.kinds && kind_valid(b,l,k) {
        Some(TypeInfo{east:as_signed(be_spec(b@,p,4),4) as i64,dst:b@[p+4]==1,abbr:b@[p+5] as usize})
    } else {None}
}

pub fn kind(b:&[u8],l:Layout,k:usize)->(r:Option<TypeInfo>)
    requires layout_at(b,l), k<l.kinds,
    ensures r==type_at(b,l,k as int), r.is_some()==kind_valid(b,l,k as int),
        r matches Some(v) ==> {
            let p=l.type0 as int+k as int*6;
            -2147483648<=v.east<=2147483647 && v.abbr<l.chars
                && v.east==as_signed(be_spec(b@,p,4),4) && v.dst==(b@[p+4]==1) && v.abbr==b@[p+5]
        },
{
    let p=l.type0+k*6;
    let raw=read_be(b,p,4);
    let off=raw as u32 as i32 as i64;
    assert(off==(if raw>=2147483648 {(raw as i64-4294967296i64) as i64} else {raw as i64})) by(bit_vector)
        requires raw<=4294967295, off==raw as u32 as i32 as i64;
    if p+5>=b.len() {return None;}
    let dst=byte(b,p+4);
    let a=byte(b,p+5) as usize;
    if dst>1 || a>=l.chars {return None;}
    Some(TypeInfo{east:off,dst:dst==1,abbr:a})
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
/// Velc's actual UTC search steps, including after an in-place file rewrite.
/// Only ordered transitions give the same partition as musl.
pub open spec fn velc_utc_descent(b:&[u8],l:Layout,t:int,a:int,z:int)->int
    decreases z-a
{
    if a>=z {a} else {
        let m=a+(z-a)/2;
        if event_at(b,l,m)<=t {velc_utc_descent(b,l,t,m+1,z)} else {velc_utc_descent(b,l,t,a,m)}
    }
}

pub fn upper_bound(b:&[u8],l:Layout,t:i64)->(o:usize)
    requires layout_at(b,l),
    ensures o<=l.events, o==velc_utc_descent(b,l,t as int,0,l.events as int),
        valid_events(b,l) ==> (forall|i:int| 0<=i<o ==> #[trigger] event_at(b,l,i)<=t),
        valid_events(b,l) ==> (forall|i:int| o<=i<l.events ==> #[trigger] event_at(b,l,i)>t),
{
    let mut a=0usize;
    let mut z=l.events;
    while a<z
        invariant layout_at(b,l),a<=z<=l.events,
          velc_utc_descent(b,l,t as int,a as int,z as int)==velc_utc_descent(b,l,t as int,0,l.events as int),
          valid_events(b,l) ==> (forall|i:int| 0<=i<a ==> #[trigger] event_at(b,l,i)<=t),
          valid_events(b,l) ==> (forall|i:int| z<=i<l.events ==> #[trigger] event_at(b,l,i)>t),
        decreases z-a,
    {
        let m=a+(z-a)/2;
        let e=time_at(b,l,m);
        proof { assert(m as int==a as int+(z as int-a as int)/2); }
        if e<=t {
            proof { if valid_events(b,l) {
                assert forall|k:int| 0<=k<=m implies #[trigger] event_at(b,l,k)<=t by {
                    if k<m {assert(event_at(b,l,k)<event_at(b,l,m as int));}
                }
            } }
            a=m+1;
        } else {
            proof { if valid_events(b,l) {
                assert forall|k:int| m<=k<l.events implies #[trigger] event_at(b,l,k)>t by {
                    if m<k {assert(event_at(b,l,m as int)<event_at(b,l,k));}
                }
            } }
            z=m;
        }
    }
    a
}
// The reference searches wall time using the type immediately before the
// candidate transition. The adjusted keys need not be sorted.
pub open spec fn wall_search(b:&[u8],l:Layout,t:int,first_east:int,a:int,n:int)->Option<int>
    decreases n
{
    if n<=1 {
        Some(if a==0 && t-first_east<event_at(b,l,0) {0} else {a+1})
    } else {
        let m=a+n/2;
        let k=b@[l.ids0 as int+m-1] as int;
        if k>=l.kinds || !kind_valid(b,l,k) {None} else {
            let east=as_signed(be_spec(b@,l.type0 as int+k*6,4),4);
            if t-east<event_at(b,l,m) {wall_search(b,l,t,first_east,a,n/2)}
            else {wall_search(b,l,t,first_east,m,n-n/2)}
        }
    }
}

pub fn historical_wall_band(b:&[u8],l:Layout,t:i64,first_east:i64)->(o:Option<usize>)
    requires layout_at(b,l),l.events>0,
      -71_000_000_000_000_000<=t<=71_000_000_000_000_000,
      -2147483648<=first_east<=2147483647,
    ensures match o {
        Some(i)=>i<=l.events && (i==0 ==> (t as int-first_east as int)<event_at(b,l,0))
            && wall_search(b,l,t as int,first_east as int,0,l.events as int)==Some(i as int),
        None=>wall_search(b,l,t as int,first_east as int,0,l.events as int)==None
    },
{
    let mut a=0usize;
    let mut n=l.events;
    while n>1
        invariant layout_at(b,l),l.events>0,0<n<=l.events,a as int+n<=l.events,
          -71_000_000_000_000_000<=t<=71_000_000_000_000_000,
          wall_search(b,l,t as int,first_east as int,a as int,n as int)
              ==wall_search(b,l,t as int,first_east as int,0,l.events as int),
        decreases n,
    {
        let m=a+n/2;
        let k=event_kind(b,l,m-1);
        proof {
            assert(m as int==a as int+n as int/2);
            assert(k==b@[l.ids0 as int+m as int-1]);
        }
        if k>=l.kinds {return None;}
        let Some(ty)=kind(b,l,k)else{return None;};
        if t-ty.east<time_at(b,l,m){n/=2;}
        else {a=m;n-=n/2;}
    }
    if a==0 && t-first_east<time_at(b,l,0){Some(0)}else{Some(a+1)}
}

pub open spec fn transition_type(b:&[u8],l:Layout,i:int)->Option<TypeInfo> {
    type_at(b,l,b@[l.ids0 as int+i] as int)
}

#[inline(always)]
fn event_type(b:&[u8],l:Layout,i:usize)->(r:Option<TypeInfo>)
    requires layout_at(b,l),i<l.events,
    ensures r==transition_type(b,l,i as int),
        r matches Some(v) ==> v.abbr<l.chars && -2147483648<=v.east<=2147483647,
{
    let k=event_kind(b,l,i);
    if k>=l.kinds {None} else {kind(b,l,k)}
}

pub type FileChoice = Result<Option<(TypeInfo,i64)>,()>;

pub open spec fn band_value(b:&[u8],l:Layout,standard:int,after:int)->FileChoice {
    let index=if after>0 {after-1} else {0};
    if l.events==0 {
        match type_at(b,l,0) { Some(now)=>Ok(Some((now,now.east))), None=>Err(()) }
    } else if index+1==l.events {
        Ok(None)
    } else if after==0 {
        match (type_at(b,l,standard),transition_type(b,l,0)) {
            (Some(now),Some(next))=>Ok(Some((now,next.east))), _=>Err(()),
        }
    } else {
        match (transition_type(b,l,index),transition_type(b,l,index+1)) {
            (Some(now),Some(next))=> {
                let prev=if index>0 {transition_type(b,l,index-1)} else {Some(now)};
                match prev {
                    Some(prev)=>Ok(Some((now,if prev.dst!=now.dst {prev.east}
                        else if next.dst!=now.dst {next.east} else {now.east}))),
                    None=>Err(()),
                }
            },
            _=>Err(()),
        }
    }
}

#[inline(always)]
fn band_type(b:&[u8],l:Layout,standard:usize,after:usize)->(r:FileChoice)
    requires layout_at(b,l),standard<l.kinds,after<=l.events,
    ensures r==band_value(b,l,standard as int,after as int),
        r matches Ok(Some((ty,east))) ==> ty.abbr<l.chars && -2147483648<=ty.east<=2147483647
            && -2147483648<=east<=2147483647,
{
    if l.events==0 {
        let Some(now)=kind(b,l,0) else {return Err(());};
        return Ok(Some((now,now.east)));
    }
    let index=after.saturating_sub(1);
    // The rule also applies before the only transition of a file.
    if index+1==l.events {return Ok(None);}
    if after==0 {
        let Some(now)=kind(b,l,standard) else {return Err(());};
        let Some(next)=event_type(b,l,0) else {return Err(());};
        return Ok(Some((now,next.east)));
    }
    let Some(now)=event_type(b,l,index) else {return Err(());};
    let Some(next)=event_type(b,l,index+1) else {return Err(());};
    let mut east=if next.dst!=now.dst {next.east} else {now.east};
    if index>0 {
        let Some(prev)=event_type(b,l,index-1) else {return Err(());};
        if prev.dst!=now.dst {east=prev.east;}
    }
    Ok(Some((now,east)))
}

pub open spec fn file_value(b:&[u8],l:Layout,standard:int,t:int,local:bool)->FileChoice {
    if l.events==0 {band_value(b,l,standard,0)}
    else if !local {band_value(b,l,standard,velc_utc_descent(b,l,t,0,l.events as int))}
    else {
        match type_at(b,l,standard) {
            Some(first)=>match wall_search(b,l,t,first.east as int,0,l.events as int) {
                Some(after)=>band_value(b,l,standard,after), None=>Err(()),
            },
            None=>Err(()),
        }
    }
}

/// Select from the table before observing the public rule state.
#[inline(always)]
pub fn file_type(b:&[u8],l:Layout,standard:usize,t:i64,local:bool)->(r:FileChoice)
    requires layout_at(b,l),standard<l.kinds,
        -71_000_000_000_000_000<=t<=71_000_000_000_000_000,
    ensures r==file_value(b,l,standard as int,t as int,local),
        valid_events(b,l) && l.events>0 && !local ==> exists|after:int| 0<=after<=l.events
            && r==#[trigger] band_value(b,l,standard as int,after)
            && (forall|i:int| 0<=i<after ==> #[trigger] event_at(b,l,i)<=t)
            && (forall|i:int| after<=i<l.events ==> #[trigger] event_at(b,l,i)>t),
        r matches Ok(Some((ty,east))) ==> ty.abbr<l.chars && -2147483648<=ty.east<=2147483647
            && -2147483648<=east<=2147483647,
{
    hide(wall_search);
    hide(velc_utc_descent);
    if l.events==0 {return band_type(b,l,standard,0);}
    let after=if !local {
        upper_bound(b,l,t)
    } else {
        let Some(first)=kind(b,l,standard) else {return Err(());};
        let Some(after)=historical_wall_band(b,l,t,first.east) else {return Err(());};
        after
    };
    band_type(b,l,standard,after)
}

}
