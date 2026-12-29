use vstd::prelude::*;
verus! {
pub const AF_INET: i32 = 2;
pub const AF_INET6: i32 = 10;
pub const SOCK_CLOEXEC: i32 = 0x80000;
pub const SOCK_NONBLOCK: i32 = 0x800;
pub const SOCK_FLAGS: i32 = SOCK_CLOEXEC | SOCK_NONBLOCK;
pub const EINVAL: i32 = 22;
pub const EAFNOSUPPORT: i32 = 97;
pub const EPROTONOSUPPORT: i32 = 93;
pub const ENOSYS: i32 = 38;
pub const ENOSPC: i32 = 28;
pub const ERR_START: usize = usize::MAX - 4094;
pub const TEXT_MAX: usize = 46;
pub const SOURCE_MAX: usize = 64;

#[inline(always)]
pub fn raw_errno(r:usize)->(e:i32)
    ensures if r>=ERR_START { 1<=e<=4095 && r as int + e as int == usize::MAX as int + 1 } else { e==0 }
{
    if r>=ERR_START { (usize::MAX-r+1) as i32 } else { 0 }
}

#[inline(always)]
pub fn socket_fallback(r:usize,how:i32)->(retry:bool)
    ensures retry <==> how & SOCK_FLAGS != 0 && r >= ERR_START
        && (r as int + EINVAL as int == usize::MAX as int + 1
        || r as int + EPROTONOSUPPORT as int == usize::MAX as int + 1),
{
    let e=raw_errno(r);
    how & SOCK_FLAGS != 0 && (e==EINVAL || e==EPROTONOSUPPORT)
}

#[inline(always)]
pub fn accept_fallback(r:usize)->(retry:bool)
    ensures retry <==> r >= ERR_START
        && (r as int + EINVAL as int == usize::MAX as int + 1
        || r as int + ENOSYS as int == usize::MAX as int + 1),
{
    let e=raw_errno(r);
    e==EINVAL || e==ENOSYS
}

#[inline(always)]
pub fn only_flags(flags:i32)->(ok:bool)
    ensures ok <==> flags & !SOCK_FLAGS == 0,
{ flags & !SOCK_FLAGS == 0 }

#[inline(always)]
#[allow(clippy::manual_rotate)]
pub fn swap16(x:u16)->(r:u16)
    ensures r as int == 256 * (x as int % 256) + x as int / 256,
        r as int % 256 == x as int / 256, r as int / 256 == x as int % 256,
        256 * (r as int % 256) + r as int / 256 == x as int,
{
    let hi=x/256;
    let lo=x%256;
    256*lo+hi
}
#[inline(always)]
pub fn swap32(x:u32)->(r:u32)
    ensures r as int ==
        (x as int % 256) * 16777216 + ((x as int / 256) % 256) * 65536
        + ((x as int / 65536) % 256) * 256 + x as int / 16777216,
        (r & 255u32) == (x >> 24),
        ((r >> 8) & 255u32) == ((x >> 16) & 255u32),
        ((r >> 16) & 255u32) == ((x >> 8) & 255u32),
        (r >> 24) == (x & 255u32),
        (r << 24 | ((r & 0xff00u32) << 8) | ((r >> 8) & 0xff00u32) | r >> 24) == x,
{
    let r=(x%256)*16777216 + ((x/256)%256)*65536
        + ((x/65536)%256)*256 + x/16777216;
    assert((r & 255u32) == (x >> 24)
        && ((r >> 8) & 255u32) == ((x >> 16) & 255u32)
        && ((r >> 16) & 255u32) == ((x >> 8) & 255u32)
        && (r >> 24) == (x & 255u32)
        && (r << 24 | ((r & 0xff00u32) << 8) | ((r >> 8) & 0xff00u32) | r >> 24) == x) by(bit_vector)
        requires r == ((x%256u32)*16777216u32 + ((x/256u32)%256u32)*65536u32
                      + ((x/65536u32)%256u32)*256u32 + x/16777216u32) as u32;
    r
}

#[inline(always)]
#[allow(clippy::manual_range_contains)]
pub fn digit10(ch:u8)->(r:Option<u8>)
    ensures match r {
        Some(d)=> b'0'<=ch<=b'9' && d<=9 && ch as int == b'0' as int + d as int,
        None=> !(b'0'<=ch<=b'9'),
    },
{
    if b'0'<=ch && ch<=b'9' { Some(ch-b'0') } else { None }
}
#[inline(always)]
#[allow(clippy::manual_range_contains)]
pub fn digit16(ch:u8)->(r:Option<u8>)
    ensures match r {
        Some(d)=> d<16 &&
            ((b'0'<=ch<=b'9' && ch as int == b'0' as int+d as int)
            || (b'a'<=ch<=b'f' && ch as int == b'a' as int+d as int-10)
            || (b'A'<=ch<=b'F' && ch as int == b'A' as int+d as int-10)),
        None=> !(b'0'<=ch<=b'9' || b'a'<=ch<=b'f' || b'A'<=ch<=b'F'),
    },
{
    if b'0'<=ch && ch<=b'9' { Some(ch-b'0') }
    else if b'a'<=ch && ch<=b'f' { Some(ch-b'a'+10) }
    else if b'A'<=ch && ch<=b'F' { Some(ch-b'A'+10) }
    else { None }
}

pub open spec(checked) fn dec_value(s: Seq<u8>, start: int, digits: nat)->int
    recommends 0<=start && start+digits<=s.len(),
    decreases digits,
{
    if digits==0 { 0int }
    else { dec_value(s,start,(digits-1) as nat)*10 + s[start+digits-1] as int-b'0' as int }
}

pub open spec fn hex_digit_spec(ch:u8)->int {
    if b'0'<=ch<=b'9' { ch as int-b'0' as int }
    else if b'a'<=ch<=b'f' { ch as int-b'a' as int+10 }
    else if b'A'<=ch<=b'F' { ch as int-b'A' as int+10 }
    else { -1int }
}

pub open spec(checked) fn hex_value(s:Seq<u8>,start:int,digits:nat)->int
    recommends 0<=start && start+digits<=s.len(),
    decreases digits,
{
    if digits==0 { 0int }
    else { hex_value(s,start,(digits-1) as nat)*16 + hex_digit_spec(s[start+digits-1]) }
}

pub struct Number { pub end:usize, pub value:u16 }

pub fn decimal(s:&[u8],start:usize)->(r:Option<Number>)
    requires start<=s.len(),
    ensures match r {
        Some(n)=> start<n.end<=s.len() && n.end as int-start as int<=3
            && n.value<=255 && n.value as int==dec_value(s@,start as int,(n.end-start) as nat) && (n.end as int-start as int>1 ==> s[start as int]!=b'0')
            && forall|i:int| start<=i<n.end ==> b'0' <= #[trigger] s[i] <= b'9',
        None=>true,
    },
{
    let mut end=start;
    let mut n=0;
    let mut value=0u16;
    while end<s.len() && n<3
        invariant start<=end<=s.len(), n<=3, end as int==start as int+n as int,
            value as int==dec_value(s@,start as int,n as nat),
            value <= (if n==0 {0int} else if n==1 {9int} else if n==2 {99int} else {999int}),
            forall|i:int| start<=i<end ==> b'0' <= #[trigger] s[i] <= b'9',
        decreases 3-n,
    {
        let Some(d)=digit10(s[end]) else { break; };
        proof { reveal_with_fuel(dec_value,2); }
        value=value*10+d as u16;
        end+=1;
        n+=1;
    }
    if n==0 || value>255 || (n>1 && start<s.len() && s[start]==b'0') { None }
    else { Some(Number{end,value}) }
}

pub struct V4 {
    pub data:[u8;4],
    pub written:usize,
    pub valid:bool,
    #[allow(dead_code)] pub spans:Ghost<Seq<(int,int)>>,
}

pub open spec fn v4_piece(s:Seq<u8>,span:(int,int),value:u8) -> bool {
    0<=span.0<span.1<=s.len() && span.1<=span.0+3
    && (span.1>span.0+1 ==> s[span.0]!=b'0')
    && value as int==dec_value(s,span.0,(span.1-span.0) as nat)
    && (forall|j:int| span.0<=j<span.1 ==> b'0'<= #[trigger] s[j] <=b'9')
}
pub open spec fn octet_spans(s:Seq<u8>,start:int,out:Seq<u8>,spans:Seq<(int,int)>) -> bool {
    spans.len()<=4 && out.len()==4 &&
    forall|i:int| 0<=i<spans.len() ==> v4_piece(s,#[trigger] spans[i],out[i])
        && if i==0 { spans[i].0==start }
           else { spans[i].0==spans[i-1].1+1 && spans[i-1].1<s.len() && s[spans[i-1].1]==b'.' }
}

#[verifier::rlimit(20)]
pub fn ipv4(s:&[u8],start:usize)->(r:V4)
    requires start<=s.len(),
    ensures r.written<=4, r.spans@.len()==r.written,
        octet_spans(s@,start as int,r.data@,r.spans@),
        r.valid ==> r.written==4 && r.spans@[3].1==s.len(),
{
    let mut data=[0u8;4];
    let mut i=0usize;
    let mut pos=start;
    let ghost mut spans=Seq::<(int,int)>::empty();
    proof { assert(octet_spans(s@,start as int,data@,spans)); }
    while i<4
        invariant i<=4, start<=pos<=s.len(),
            spans.len()==i, octet_spans(s@,start as int,data@,spans),
            if i==0 {pos==start}
            else { pos as int==spans[i as int-1].1+1 && s[spans[i as int-1].1]==b'.' },
        decreases 4-i,
    {
        let Some(d)=decimal(s,pos) else { return V4{data,written:i,valid:false,spans:Ghost(spans)}; };
        let ghost old_data=data@;
        let ghost old_spans=spans;
        data[i]=d.value as u8;
        proof {
            spans=spans.push((pos as int,d.end as int));
            assert forall|j:int| 0<=j<spans.len() implies
                v4_piece(s@,#[trigger] spans[j],data@[j])
                && if j==0 { spans[j].0==start }
                   else { spans[j].0==spans[j-1].1+1 && spans[j-1].1<s.len() && s[spans[j-1].1]==b'.' }
            by {
                if j<i {
                    assert(old_spans[j]==spans[j]);
                    assert(old_data[j]==data@[j]);
                } else {
                    assert(j==i);
                    assert(v4_piece(s@,spans[j],data@[j]));
                }
            }
            assert(octet_spans(s@,start as int,data@,spans));
        }
        pos=d.end;
        i+=1;
        if pos==s.len() && i==4 { return V4{data,written:i,valid:true,spans:Ghost(spans)}; }
        if pos>=s.len() || s[pos]!=b'.' { return V4{data,written:i,valid:false,spans:Ghost(spans)}; }
        pos+=1;
    }
    V4{data,written:i,valid:false,spans:Ghost(spans)}
}

pub fn hex_number(s:&[u8],start:usize)->(r:Option<Number>)
    requires start<=s.len(),
    ensures match r {
        Some(n)=> start<n.end<=s.len() && n.end as int-start as int<=4
            && n.value as int==hex_value(s@,start as int,(n.end-start) as nat)
            && forall|i:int| start<=i<n.end ==> hex_digit_spec(#[trigger] s[i])>=0,
        None=>true,
    },
{
    let mut end=start;
    let mut n=0;
    let mut value=0u16;
    while end<s.len() && n<4
        invariant start<=end<=s.len(), n<=4, end as int==start as int+n as int,
            value as int==hex_value(s@,start as int,n as nat),
            forall|i:int| start<=i<end ==> hex_digit_spec(#[trigger] s[i])>=0,
            value <= (if n==0 {0int} else if n==1 {15int} else if n==2 {255int} else if n==3 {4095int} else {65535int}),
        decreases 4-n,
    {
        let Some(d)=digit16(s[end]) else { break; };
        proof {
            reveal_with_fuel(hex_value,2);
            assert(d as int==hex_digit_spec(s[end as int]));
        }
        value=value*16+d as u16;
        end+=1;
        n+=1;
    }
    if n==0 { None } else { Some(Number{end,value}) }
}

pub struct Expand { pub hole:usize, pub gap:usize }
#[inline(always)]
pub fn expand_plan(groups:usize,hole:Option<usize>)->(r:Option<Expand>)
    ensures match r {
        Some(p)=> groups<=8 && p.hole<=groups && p.hole as int+p.gap as int<=8
            && p.gap as int+groups as int==8 && (p.gap>0 <==> hole.is_some()),
        None=>true,
    },
{
    if groups>8 { return None; }
    match hole {
        Some(h) if h<=groups && groups<8 => Some(Expand{hole:h,gap:8-groups}),
        None if groups==8 => Some(Expand{hole:8,gap:0}),
        _=>None,
    }
}
#[inline(always)]
pub fn expand_slot(plan:&Expand,_groups:usize,i:usize)->(r:Option<usize>)
    requires plan.hole<=_groups<=8, _groups as int+plan.gap as int==8, i<8,
    ensures match r {
        Some(x)=> x<_groups && (if i<plan.hole { x==i }
            else { i as int>=plan.hole as int+plan.gap as int && x as int==i as int-plan.gap as int }),
        None=> plan.hole<=i && (i as int)<plan.hole as int+plan.gap as int,
    },
{
    if i<plan.hole { Some(i) }
    else if i<plan.hole+plan.gap { None }
    else { Some(i-plan.gap) }
}

pub open spec fn expand_word(words:Seq<u16>,plan:&Expand,i:int)->u16
    recommends 0<=i<8, words.len()==8,
{
    if i<plan.hole { words[i] }
    else if i<(plan.hole as int+plan.gap as int) { 0 }
    else { words[i-plan.gap] }
}

pub struct V6 { pub data:[u8;16],pub valid:bool }

pub fn expand_groups(words:&[u16;8],count:usize,plan:&Expand)->(r:[u8;16])
    requires plan.hole<=count<=8, count as int+plan.gap as int==8,
    ensures forall|i:int| 0<=i<8 ==> (256* #[trigger] r@[2*i] as int+r@[2*i+1] as int)
        == expand_word(words@,plan,i) as int,
{
    let mut bytes=[0u8;16];
    let mut i=0;
    while i<8
        invariant i<=8, plan.hole<=count<=8, count as int+plan.gap as int==8,
            forall|j:int| 0<=j<i ==> (256* #[trigger] bytes@[2*j] as int+bytes@[2*j+1] as int)
                == expand_word(words@,plan,j) as int,
        decreases 8-i,
    {
        let w=match expand_slot(plan,count,i) {
            Some(n) => {
                if n>=8 { return bytes; }
                words[n]
            }
            None => 0,
        };
        let hi=w/256;
        let lo=w%256;
        proof { assert(w as int==256*hi as int+lo as int); }
        bytes[2*i]=hi as u8;
        bytes[2*i+1]=lo as u8;
        proof {
            assert(w==expand_word(words@,plan,i as int));
            assert(256*bytes@[2*(i as int)] as int+bytes@[2*(i as int)+1] as int==w as int);
        }
        i+=1;
    }
    bytes
}

pub fn overlay_ipv4(mut base:[u8;16],dotted:&V4)->(r:[u8;16])
    requires dotted.written<=4,
    ensures
        forall|i:int| 0<=i<16 ==> #[trigger] r@[i] ==
            if 12<=i<12+dotted.written { dotted.data@[i-12] } else { base@[i] },
{
    let ghost before=base@;
    let mut i=0;
    while i<dotted.written && i<4
        invariant i<=dotted.written<=4,
            forall|j:int| 0<=j<16 ==> #[trigger] base@[j] ==
                if 12<=j<12+i { dotted.data@[j-12] } else { before[j] },
        decreases dotted.written-i,
    {
        base[12+i]=dotted.data[i];
        i+=1;
    }
    base
}

#[allow(clippy::question_mark)] // Verus reasons over the explicit Option branches.
fn finish6(words:&[u16;8],count:usize,hole:Option<usize>,dotted:Option<V4>)->(r:Option<V6>)
    requires count<=8, dotted.is_some() ==> dotted.unwrap().written<=4,
    ensures r.is_some() ==> (r.unwrap().valid <==> (dotted.is_none() || dotted.unwrap().valid)),
{
    let Some(plan)=expand_plan(count,hole) else { return None; };
    let base=expand_groups(words,count,&plan);
    match dotted {
        Some(d) => Some(V6 {data:overlay_ipv4(base,&d),valid:d.valid}),
        None => Some(V6 {data:base,valid:true}),
    }
}

#[verifier::rlimit(20)]
#[allow(clippy::len_zero)] // Verus keeps executable and mathematical length tests aligned.
#[allow(clippy::question_mark)] // Verus reasons over the explicit Option branches.
pub fn ipv6(s:&[u8])->(r:Option<V6>)
    ensures s.len()==0 ==> r.is_none(),
{
    if s.len()==0 { return None; }
    let mut words=[0u16;8];
    let mut count=0;
    let mut pos=0;
    let mut hole=None;
    if s.len()>0 && s[0]==b':' {
        if s.len()<2 || s[1]!=b':' { return None; }
        hole=Some(0);
        pos=2;
    }
    while pos<s.len()
        invariant pos<=s.len(), count<=8, hole.is_some() ==> hole.unwrap()<=count,
        decreases s.len()-pos,
    {
        let start=pos;
        let Some(d)=hex_number(s,start) else { return None; };
        pos=d.end;
        if pos<s.len() && s[pos]==b'.' {
            if count>6 || (hole.is_none() && count!=6) { return None; }
            let Some(slot)=group_slot(count,true) else { return None; };
            if slot.index>=8 { return None; }
            words[slot.index]=d.value;
            let dotted=ipv4(s,start);
            return finish6(&words,slot.len,hole,Some(dotted));
        }
        let Some(slot)=group_slot(count,false) else { return None; };
        if slot.index>=8 { return None; }
        words[slot.index]=d.value;
        count=slot.len;
        if pos==s.len() { break; }
        if pos>=s.len() || s[pos]!=b':' { return None; }
        pos+=1;
        if pos<s.len() && s[pos]==b':' {
            if hole.is_some() { return None; }
            hole=Some(count);
            pos+=1;
        } else if pos==s.len() { return None; }
    }
    if count==0 && hole.is_none() { return None; }
    finish6(&words,count,hole,None)
}

pub open spec fn zero_span(words:Seq<u16>, i:int, n:int)->bool {
    0<=i && 0<=n && i+n<=8 && (forall|j:int| i<=j<i+n ==> #[trigger] words[j]==0)
}

pub fn zero_len(slots:&[u16;8],i:usize)->(r:usize)
    requires i<=8,
    ensures
        zero_span(slots@,i as int,r as int),
        i+r<8 ==> slots[(i+r) as int]!=0,
        forall|k:int| #[trigger] zero_span(slots@,i as int,k) ==> k<=r,
{
    let mut n=i;
    while n<8 && slots[n]==0
        invariant i<=n<=8, forall|j:int| i<=j<n ==> #[trigger] slots[j]==0,
        decreases 8-n,
    { n+=1; }
    let r=n-i;
    proof {
        assert forall|k:int| #[trigger] zero_span(slots@,i as int,k) implies k<=r by {
            if k>r {
                assert(i<=n<i+k<=8);
                assert(slots[n as int]==0);
            }
        }
    }
    r
}

pub struct Run { pub at:usize, pub len:usize }
pub fn compression(words:&[u16;8])->(r:Run)
    ensures
        r.len==0 || (2<=r.len && zero_span(words@,r.at as int,r.len as int)),
        forall|j:int,k:int| 2<=k && #[trigger] zero_span(words@,j,k) ==>
            k<=r.len && (k==r.len ==> r.at<=j),
{
    let mut at=8;
    let mut len=0;
    let mut i=0;
    while i<8
        invariant i<=8, len==0 || (2<=len && at<i && zero_span(words@,at as int,len as int)),
            forall|j:int,k:int| j<i && 2<=k && #[trigger] zero_span(words@,j,k) ==>
                k<=len && (k==len ==> at<=j),
        decreases 8-i,
    {
        let n=zero_len(words,i);
        let _old=at;
        let _longest=len;
        if n>=2 && n>len { at=i;len=n; }
        proof {
            assert forall|j:int,k:int| j<(i as int)+1 && 2<=k
                && #[trigger] zero_span(words@,j,k)
                implies k<=len && (k==len ==> at<=j) by {
                    if j<i {
                        assert(k<=_longest && (k==_longest ==> _old<=j));
                    } else {
                        assert(j==i);
                        assert(k<=n);
                    }
                }
        }
        i+=1;
    }
    Run{at,len}
}

pub struct GroupSlot { pub index:usize,pub len:usize }
#[inline(always)]
pub fn group_slot(current:usize,dotted:bool)->(r:Option<GroupSlot>)
    ensures match r {
        Some(p)=> p.index==current && current<8 && p.len<=8
            && p.len as int==current as int+(if dotted {2int}else{1int}),
        None=> current as int+(if dotted {2int}else{1int}) > 8,
    },
{
    let n=if dotted {2}else{1};
    if current>8-n { None } else { Some(GroupSlot{index:current,len:current+n}) }
}

#[inline(always)]
pub fn append_at(len:usize)->(r:Option<usize>)
    ensures match r {
        Some(n)=> n as int==len as int+1 && n<TEXT_MAX,
        None=> len as int+1>=TEXT_MAX,
    },
{
    if len>=TEXT_MAX-1 { None } else { Some(len+1) }
}

#[inline(always)]
pub fn hex_ascii(d:u8)->(r:u8)
    requires d<16,
    ensures r==if d<10 { b'0'+d } else { b'a'+(d-10) },
{
    if d<10 { b'0'+d } else { b'a'+(d-10) }
}
#[inline(always)]
pub fn octet_dec(v:u8)->(r:(u8,u8,u8))
    ensures r.0<=2, r.1<=9, r.2<=9, v as int==100*r.0 as int+10*r.1 as int+r.2 as int,
{
    let x=v/100;
    let y=(v/10)%10;
    let z=v%10;
    assert(v as int == 100*x as int + 10*y as int + z as int);
    (x,y,z)
}

pub struct Text { pub bytes:[u8;TEXT_MAX],pub len:usize,pub overflow:bool }

pub fn text_new()->(r:Text)
    ensures r.len==0, !r.overflow, forall|i:int| 0<=i<TEXT_MAX ==> #[trigger] r.bytes@[i]==0,
{
    Text{bytes:[0;TEXT_MAX],len:0,overflow:false}
}

#[inline(always)]
pub fn text_put(out:&mut Text,b:u8)
    requires old(out).len<TEXT_MAX-1, !old(out).overflow,
    ensures final(out).len as int==old(out).len as int+1, !final(out).overflow,
        final(out).bytes@ =~= old(out).bytes@.update(old(out).len as int,b),
{
    let at=out.len;
    let Some(next)=append_at(at) else { out.overflow=true;return; };
    if at>=TEXT_MAX { out.overflow=true;return; }
    out.bytes[at]=b;
    out.len=next;
}

pub fn decimal_text(out:&mut Text,v:u8)
    requires old(out).len as int+3<TEXT_MAX, !old(out).overflow,
    ensures !final(out).overflow,
        old(out).len as int+1<=final(out).len<=old(out).len as int+3,
{
    let (h,t,d)=octet_dec(v);
    if h!=0 { text_put(out,b'0'+h); }
    if h!=0||t!=0 { text_put(out,b'0'+t); }
    text_put(out,b'0'+d);
}

pub fn dotted_text(out:&mut Text,data:[u8;4])
    requires old(out).len as int+15<TEXT_MAX, !old(out).overflow,
    ensures !final(out).overflow,
        old(out).len as int+7<=final(out).len<=old(out).len as int+15,
{
    decimal_text(out,data[0]); text_put(out,b'.');
    decimal_text(out,data[1]); text_put(out,b'.');
    decimal_text(out,data[2]); text_put(out,b'.');
    decimal_text(out,data[3]);
}

pub fn hextet_text(out:&mut Text,w:u16)
    requires old(out).len as int+4<TEXT_MAX, !old(out).overflow,
    ensures !final(out).overflow,
        old(out).len as int+1<=final(out).len<=old(out).len as int+4,
{
    let d0=(w/4096) as u8;
    let d1=((w/256)%16) as u8;
    let d2=((w/16)%16) as u8;
    let d3=(w%16) as u8;
    if d0!=0 { text_put(out,hex_ascii(d0)); }
    if d0!=0||d1!=0 { text_put(out,hex_ascii(d1)); }
    if d0!=0||d1!=0||d2!=0 { text_put(out,hex_ascii(d2)); }
    text_put(out,hex_ascii(d3));
}

pub fn serialize4(data:[u8;4])->(r:Text)
    ensures !r.overflow, 7<=r.len<=15,
{
    let mut out=text_new();
    dotted_text(&mut out,data);
    out
}

fn from_net(data:[u8;16])->(r:[u16;8])
    ensures forall|i:int| 0<=i<8 ==> #[trigger] r@[i] as int ==
        256*data@[2*i] as int+data@[2*i+1] as int,
{
    let mut words=[0u16;8];
    let mut i=0;
    while i<8
        invariant i<=8, forall|j:int| 0<=j<i ==> #[trigger] words@[j] as int ==
            256*data@[2*j] as int+data@[2*j+1] as int,
        decreases 8-i,
    {
        words[i]=256*data[2*i] as u16+data[2*i+1] as u16;
        i+=1;
    }
    words
}

pub fn serialize6(data:[u8;16])->(r:Text)
    ensures !r.overflow, r.len<=40,
{
    let words=from_net(data);
    let mut out=text_new();
    if words[0]==0 && words[1]==0 && words[2]==0 && words[3]==0 && words[4]==0 && words[5]==0xffff {
        text_put(&mut out,b':'); text_put(&mut out,b':');
        text_put(&mut out,b'f'); text_put(&mut out,b'f'); text_put(&mut out,b'f'); text_put(&mut out,b'f');
        text_put(&mut out,b':');
        dotted_text(&mut out,[data[12],data[13],data[14],data[15]]);
        return out;
    }
    let run=compression(&words);
    let mut cursor=0;
    let mut sep=false;
    while cursor<8
        invariant cursor<=8, out.len as int<=cursor as int*5, !out.overflow,
            run.len==0 || (2<=run.len && run.at as int+run.len as int<=8),
        decreases 8-cursor,
    {
        if run.len>0 && cursor==run.at {
            text_put(&mut out,b':'); text_put(&mut out,b':');
            cursor+=run.len;
            sep=false;
        } else {
            if sep { text_put(&mut out,b':'); }
            sep=true;
            hextet_text(&mut out,words[cursor]);
            cursor+=1;
        }
    }
    out
}

pub enum Write { Full(usize), Truncate(usize), Empty }
#[inline(always)]
pub fn output_plan(af:i32,data:usize,cap:usize)->(r:Write)
    ensures match r {
        Write::Full(n)=> n==data && n<cap,
        Write::Truncate(n)=> af==AF_INET && cap>0 && n as int==cap as int-1 && cap<=data,
        Write::Empty=> cap<=data && (cap==0 || af!=AF_INET),
    },
{
    if data<cap { Write::Full(data) }
    else if af==AF_INET && cap>0 { Write::Truncate(cap-1) }
    else { Write::Empty }
}
}
