//! Checked output arithmetic shared by actual production Rust render paths.
//! Actual caller destination validity and physical copy are FFI trust boundaries.
use vstd::prelude::*;

verus! {
pub const MAX: usize = 2147483647;

#[inline(always)]
pub fn append(len: usize, n: usize, cap: usize) -> (r: Option<(usize, usize)>)
    ensures
        r.is_none() <==> len as int + n as int > MAX,
        r.is_some() ==> {
            let (total, written) = r.unwrap();
            total as int == len as int + n as int &&
            total <= MAX &&
            written <= n &&
            (written > 0 ==> (len as int + written as int) < cap) &&
            (written == n || written == 0 && len as int + 1 >= cap ||
                len as int + written as int + 1 == cap)
        }
{
    if len > MAX || n > MAX - len {
        None
    } else {
        let next = len + n;
        let room = if cap == 0 || len >= cap - 1 { 0 } else { cap - 1 - len };
        Some((next, if n < room { n } else { room }))
    }
}

#[inline(always)]
pub fn nul_at(len:usize, cap:usize) -> (r:Option<usize>)
    ensures
        r.is_none() <==> cap == 0,
        r.is_some() ==> r.unwrap() < cap && r.unwrap() <=len &&
            (r.unwrap() == len || r.unwrap() + 1 == cap)
{
    if cap == 0 { None }
    else if len < cap - 1 { Some(len) }
    else { Some(cap - 1) }
}
}

verus! {

#[inline(always)]
#[allow(clippy::manual_range_contains)] // Explicit branch predicates support the proof.
pub fn decimal_step(old: usize, byte: u8) -> (r: Option<usize>)
    ensures
        r.is_some() <==> b'0' <= byte <= b'9' &&
                                  old as int * 10 + (byte as int - 48) <= MAX,
        r.is_some() ==> r.unwrap() as int == old as int * 10 + byte as int - 48,
        r.is_some() ==> r.unwrap() <= MAX,
{
    if byte < b'0' || byte > b'9' {
        return None;
    }
    let digit = (byte - b'0') as usize;
    if old > (MAX - digit) / 10 {
        // The division is Euclidean over the nonnegative bound.
        assert(MAX as int - digit == 10 * ((MAX as int - digit) / 10) +
            (MAX as int - digit) % 10);
        None
    } else {
        Some(old * 10 + digit)
    }
}

#[inline(always)]
pub fn star_width(w: i32) -> (r: Option<(usize, bool)>)
    ensures
        r.is_none() <==> w == i32::MIN,
        r.is_some() ==> {
            let (width, left) = r.unwrap();
            width <= MAX && left == (w < 0) &&
            width == if w < 0 { -(w as int) } else { w as int }
        },
{
    if w == i32::MIN { None }
    else if w < 0 { Some(((-w) as usize,true)) }
    else { Some((w as usize,false)) }
}

#[inline(always)]
#[allow(clippy::implicit_saturating_sub)] // Keep the proven arithmetic visible.
pub fn width_padding(w: usize, content: usize) -> (pad: usize)
    ensures pad as int + content == if w >= content { w as int } else { content as int }
{
    if w >= content { w - content } else { 0 }
}

#[inline(always)]
pub fn int_padding(
    width: usize,
    precision: usize,
    digits: usize,
    prefix: usize,
    zero_field: bool,
) -> (r: (usize,usize))
    requires width <= MAX, precision <= MAX, digits <= 24, prefix <= 2,
    ensures {
        let (spaces, zeros) = r;
        let payload = if precision > digits { precision as int } else { digits as int };
        let total = prefix as int + payload;
        let prepad = if width as int > total { width as int - total } else { 0 };
        spaces as int + zeros + digits + prefix ==
            if width as int > total { width as int } else { total } &&
        zeros as int + digits >= precision &&
        (zero_field ==> spaces == 0 && zeros as int + digits == payload + prepad) &&
        (!zero_field ==> zeros as int + digits == payload && spaces as int == prepad)
    },
{
    let from_precision = width_padding(precision,digits);
    let spaces=width_padding(width,prefix + from_precision + digits);
    if zero_field { (0, from_precision + spaces) } else { (spaces, from_precision) }
}

#[inline(always)]
pub fn signed_magnitude(raw: u64, signed: bool) -> (r: (u64,bool))
    ensures
        r.1 == (signed && raw >= 9223372036854775808u64),
        r.1 ==> r.0 as int + raw == 18446744073709551616int,
        !r.1 ==> r.0 == raw,
{
    if signed && raw >= 9223372036854775808u64 {
        (u64::MAX-raw+1,true)
    } else {
        (raw,false)
    }
}

#[inline(always)]
pub fn effective_precision(
    given: usize, present: bool, ptr: bool, alt_octal: bool, digits: usize, nonzero: bool,
) -> (p: usize)
    requires given <= MAX, digits <= 24, !present ==> given == 0,
    ensures {
        let after_pointer = if ptr && present && given < 16 {16} else {given as int};
        let octal_pad = alt_octal && (nonzero || digits == 0);
        p <= MAX && p as int ==
            if octal_pad && after_pointer <= digits { digits as int + 1 } else { after_pointer }
    },
{
    let p = if ptr && present && given < 16 { 16 } else { given };
    if alt_octal && (nonzero || digits == 0) && p <= digits { digits + 1 } else { p }
}

#[inline(always)]
pub fn digit_step(value: u64, base: u64) -> (r: (u64,u8))
    requires base == 8 || base == 10 || base == 16,
    ensures r.0 as int * base + r.1 as int == value,
            r.1 < base, (value != 0) ==> r.0 < value,
            r.0 <= value / 8,
{
    // Split by the selected fixed radices so nonlinear solver facts do
    // not require trusting a machine division adapter.
    if base == 8 { (value/8,(value%8) as u8) }
    else if base == 10 { (value/10,(value%10) as u8) }
    else { (value/16,(value%16) as u8) }
}

#[inline(always)]
pub fn digit_byte(digit: u8, upper: bool) -> (b: u8)
    requires digit < 16,
    ensures b as int == if digit < 10 { 48 + digit as int }
                        else if upper { 65 + digit as int - 10 }
                        else { 97 + digit as int - 10 },
{
    if digit<10 { b'0'+digit }
    else if upper { b'A'+(digit-10) }
    else { b'a'+(digit-10) }
}
}

verus! {

pub open spec fn power(base: int, n: nat) -> int
    decreases n,
{
    if n == 0 { 1 } else { base * power(base,(n-1) as nat) }
}

pub open spec fn decoded(b:u8) -> int {
    if b'0' <= b <= b'9' { b as int - 48 }
    else if b'A' <= b <= b'F' { b as int - 55 }
    else { b as int - 87 }
}

pub open spec fn eval(digits: Seq<u8>,base: int) -> int
    decreases digits.len(),
{
    if digits.len()==0 { 0 }
    else { decoded(digits[0]) * power(base,(digits.len()-1) as nat) + eval(digits.drop_first(),base) }
}

proof fn quotient_bound(raw:u64,v:u64,k:nat,q:u64)
    requires k < 22, q <= v / 8, (v as int) * power(8,k) <= raw,
    ensures (q as int) * power(8,k+1) <= raw,
{
    pow_positive(8,k);
    let p=power(8,k);
    assert(q * 8 <= v);
    assert(power(8,k+1) == 8*p);
    assert(q * power(8,k+1) <= v*p) by(nonlinear_arith)
        requires q * 8 <= v, p>0, power(8,k+1) == 8*p;
}

proof fn pow_positive(base:int,k:nat)
    requires base >= 1,
    ensures power(base,k) > 0,
    decreases k,
{
    if k>0 {
        pow_positive(base,(k-1) as nat);
        let p=power(base,(k-1) as nat);
        assert(base*p>0) by(nonlinear_arith) requires base>=1, p>0;
    }
}

proof fn advance_eval(old:Seq<u8>, new:Seq<u8>, q:u64, v:u64, d:u8, b:u8, base:int)
    requires new.len()==old.len()+1, new.drop_first()==old, new[0]==b,
             decoded(b)==d, q as int * base + d as int == v,
    ensures (q as int)*power(base,new.len()) + eval(new,base) ==
            (v as int)*power(base,old.len()) + eval(old,base),
{
    let p=power(base,old.len());
    assert(power(base,new.len())==base*p);
    assert(eval(new,base)==d*p+eval(old,base));
    assert(q*power(base,new.len()) + eval(new,base) == v*p + eval(old,base))
        by(nonlinear_arith)
        requires q as int * base + d as int == v,
                 power(base,new.len())==base*p, eval(new,base)==d*p+eval(old,base);
}

#[inline(always)]
pub fn render_digits(raw:u64,base:u64,upper:bool,emit_zero:bool) -> (r:([u8;24],usize))
    requires base == 8 || base == 10 || base == 16,
    ensures {
        let (digits,start)=r;
        2 <= start <= 24 &&
        (start == 24) == (raw==0 && !emit_zero) &&
        eval(digits@.subrange(start as int,24),base as int) == raw &&
        (forall |i:int| start <= i < 24 ==>
            0 <= decoded(#[trigger] digits@[i]) < base &&
            (b'0' <= digits@[i] <= b'9' ||
             (upper && b'A' <= digits@[i] <= b'F') ||
             (!upper && b'a' <= digits@[i] <= b'f')))
    },
{
    let mut digits=[0u8;24];
    let mut start=24usize;
    let mut v=raw;
    if raw==0 && !emit_zero {
        return (digits,start);
    }
    while start>0 && (start==24 || v!=0)
        invariant
            2<=start<=24, base==8 || base==10 || base==16,
            (v as int)*power(8,(24-start) as nat) <= raw,
            (v as int)*power(base as int,(24-start) as nat) + eval(digits@.subrange(start as int,24),base as int) == raw,
            forall |i:int| start <= i < 24 ==>
                0 <= decoded(#[trigger] digits@[i]) < base &&
                (b'0' <= digits@[i] <= b'9' ||
                 (upper && b'A' <= digits@[i] <= b'F') ||
                 (!upper && b'a' <= digits@[i] <= b'f')),
        decreases start,
    {
        if start==2 {
            proof {
                assert(power(8,22)==73786976294838206464int) by(compute);
                assert(v>=1);
                assert((v as int)*73786976294838206464int > u64::MAX);
                assert(false);
            }
        }
        let ghost prev=digits@.subrange(start as int,24);
        let ghost prev_start=start;
        let (q,d)=digit_step(v,base);
        let b=digit_byte(d,upper);
        start-=1;
        digits[start]=b;
        proof {
            quotient_bound(raw,v,(24-prev_start) as nat,q);
            let curr=digits@.subrange(start as int,24);
            assert(curr.drop_first() =~= prev);
            advance_eval(prev,curr,q,v,d,b,base as int);
            assert forall |i:int| start <= i < 24 implies
                    0 <= decoded(#[trigger] digits@[i]) < base &&
                    (b'0' <= digits@[i] <= b'9' ||
                     (upper && b'A' <= digits@[i] <= b'F') ||
                     (!upper && b'a' <= digits@[i] <= b'f')) by {
                if i==start as int { assert(digits@[i]==b); }
            };
        }
        v=q;
    }
    (digits,start)
}

}

verus! {

pub open spec fn decimal_byte(b:u8) -> bool { b'0'<=b<=b'9' }

pub open spec fn decimal_value(data:Seq<u8>, n:nat) -> int
    decreases n,
{
    if n==0 { 0 }
    else { 10 * decimal_value(data,(n-1) as nat) + data[n-1] as int - 48 }
}

pub open spec fn terminated(data:Seq<u8>) -> bool {
    exists |i:int| 0 <= i < data.len() && #[trigger] data[i]==0
}

#[verifier::external_body]
#[inline(always)]
pub(super) unsafe fn observe(p:*const u8,offset:usize,Ghost(data):Ghost<Seq<u8>>) -> (b:u8)
    requires offset < data.len(), data.len() <= isize::MAX,
    ensures b == data[offset as int]
{
    // FFI caller provides the actual readable region modeled by data.
    // All control flow indices are proven before reaching this byte load.
    unsafe { p.add(offset).read() }
}

#[inline(always)]
#[allow(clippy::manual_range_contains)] // Explicit predicates for solver-visible branch.
pub unsafe fn decimal_scan(p:*const u8,Ghost(data):Ghost<Seq<u8>>) -> (r:Option<(usize,usize)>)
    requires terminated(data),data.len()<=isize::MAX,
    ensures
        r.is_some() ==> {
            let (n,value)=r.unwrap();
            n<data.len() && !decimal_byte(data[n as int]) &&
            (forall |i:int| 0<=i<n ==> decimal_byte(#[trigger] data[i])) &&
            value as int==decimal_value(data,n as nat) && value<=MAX
        },
        r.is_none() ==> exists |n:int| 1<=n<=data.len() &&
            (forall |i:int| 0<=i<n ==> decimal_byte(#[trigger] data[i])) &&
            #[trigger] decimal_value(data,n as nat)>MAX,
{
    let mut i=0;
    let mut value=0;
    loop
        invariant
            terminated(data), data.len()<=isize::MAX,
            i<=data.len(), value<=MAX,
            value as int==decimal_value(data,i as nat),
            forall |k:int| 0<=k<i ==> decimal_byte(#[trigger] data[k]),
        decreases data.len()-i,
    {
        proof {
            let nul=choose |n:int| 0<=n<data.len() && #[trigger] data[n]==0;
            if i==data.len() { assert(decimal_byte(data[nul])); }
        }
        // SAFETY: offset is proven in range; caller supplies the truthful view.
        let b=unsafe{observe(p,i,Ghost(data))};
        if b<b'0' || b>b'9' { return Some((i,value)); }
        proof {
            assert forall |k:int| 0<=k<i+1 implies decimal_byte(#[trigger] data[k]) by {
                if k==i as int { assert(data[k]==b); }
            };
            assert(decimal_value(data,(i+1) as nat)==value*10+b as int-48);
        }
        match decimal_step(value,b) {
            Some(next)=>{value=next;i+=1;},
            None=>{
                proof {
                    assert(decimal_value(data,(i+1) as nat)>MAX);
                    assert(exists |n:int| 1<=n<=data.len() &&
                        (forall |k:int| 0<=k<n ==> decimal_byte(#[trigger] data[k])) &&
                        #[trigger] decimal_value(data,n as nat)>MAX) by {
                        assert(1<=i+1<=data.len());
                    };
                }
                return None;
            }
        }
    }
}

pub open spec fn covers(data:Seq<u8>, limit:usize)->bool {
    limit<=data.len() || terminated(data)
}

#[inline(always)]
pub unsafe fn cstr_len(p:*const u8, limit:usize,Ghost(data):Ghost<Seq<u8>>) -> (r:usize)
    requires covers(data,limit),data.len()<=isize::MAX,
    ensures r<=limit,r<=data.len(),
        (forall |i:int| 0<=i<r ==> #[trigger] data[i]!=0),
        r<limit ==> r<data.len() && data[r as int]==0,
{
    let mut i=0;
    while i<limit
        invariant covers(data,limit),data.len()<=isize::MAX,i<=data.len(),i<=limit,
            forall |k:int| 0<=k<i ==> #[trigger] data[k]!=0,
        decreases limit-i,
    {
        proof {
            if i==data.len() {
                let nul=choose |n:int| 0<=n<data.len() && #[trigger] data[n]==0;
                assert(data[nul]!=0);
            }
        }
        // SAFETY: index is proven in the supplied view; capacity comes from FFI.
        if unsafe{observe(p,i,Ghost(data))}==0 {return i}
        i+=1;
    }
    i
}

}

verus! {

#[inline(always)]
pub fn io_count(size:usize,count:usize)->(r:Option<usize>)
    ensures r.is_some() <==> size as int * count <= isize::MAX,
            r.is_some() ==> r.unwrap() as int == size as int * count,
{
    let max=isize::MAX as usize;
    if size==0 {
        Some(0)
    } else if count>max/size {
        assert(size as int * count > max) by(nonlinear_arith)
            requires count>max/size, size>0;
        None
    } else {
        assert(size as int * count <= max) by(nonlinear_arith)
            requires count<=max/size, size>0;
        Some(size*count)
    }
}

}

verus! {
pub const RD:u8=1;
pub const WR:u8=2;
pub const O_APPEND:i32=0o2000;
pub const MODE_PLUS:u8=1;
pub const MODE_CLOEXEC:u8=2;
pub const MODE_EXCLUSIVE:u8=4;

pub struct ModePlan {
    pub access:u8,
    pub flags:i32,
    pub append:bool,
    pub cloexec:bool,
}

pub open spec fn correct_mode(r:ModePlan,first:u8,opts:u8) -> bool {
    let plus = (opts & MODE_PLUS)!=0;
    let append = first==b'a';
    let cloexec = (opts & MODE_CLOEXEC)!=0;
    let exclusive = (opts & MODE_EXCLUSIVE)!=0;
    let disposition =
        if first==b'r' {0i32} else if first==b'w' {0o1100i32} else if first==b'a' {0o2100i32} else {0o100i32};
    let access_mode = if plus {2i32} else if first==b'r' {0i32} else {1i32};
    r.append==append && r.cloexec==cloexec &&
    r.access==(if plus {3u8} else if first==b'r'{RD}else{WR}) &&
    r.flags==(access_mode|disposition|(if cloexec{0o2000000i32}else{0i32})|
                  (if exclusive{0o200i32}else{0i32}))
}

#[inline(always)]
fn build_mode(first:u8,opts:u8)->(r:ModePlan)
    ensures correct_mode(r,first,opts)
{
    let append=first==b'a';
    let plus=opts & MODE_PLUS!=0;
    let cloexec=opts & MODE_CLOEXEC!=0;
    let exclusive=opts & MODE_EXCLUSIVE!=0;
    let base=if plus{2i32}else if first==b'r'{0i32}else{1i32};
    let disposition=if first==b'r'{0i32}else if first==b'w'{0o1100i32}else if first==b'a'{0o2100i32}else{0o100i32};
    let flags=base|disposition|(if cloexec{0o2000000i32}else{0i32})|
                  (if exclusive{0o200i32}else{0i32});
    let access=if plus{3}else if first==b'r'{RD}else{WR};
    ModePlan{access,flags,append,cloexec}
}

pub open spec fn opt_byte(c:u8)->Option<u8> {
    if c==b'b'{Some(0)}else if c==b'+'{Some(MODE_PLUS)}
    else if c==b'e'{Some(MODE_CLOEXEC)}
    else if c==b'x'{Some(MODE_EXCLUSIVE)}
    else{None}
}

pub open spec fn permissive_options(data:Seq<u8>,i:nat)->u8
    decreases i
{
    if i==0 {0} else {
        permissive_options(data,(i-1) as nat) | opt_byte(data[i-1]).unwrap_or(0)
    }
}

#[inline(always)]
pub(super) unsafe fn raw_mode_flags(p:*const u8,Ghost(data):Ghost<Seq<u8>>) -> (r:ModePlan)
    requires terminated(data),data.len()<=isize::MAX,
    ensures exists |i:int| 0<=i<data.len() && #[trigger] data[i]==0 &&
        (forall |k:int| 0<=k<i ==> #[trigger] data[k]!=0) &&
        correct_mode(r,data[0],permissive_options(data,i as nat)),
{
    let first=unsafe{observe(p,0,Ghost(data))};
    let mut i=0usize;
    let mut opts=0u8;
    loop
        invariant terminated(data),data.len()<=isize::MAX,0<=i<=data.len(),
            first==data[0],opts==permissive_options(data,i as nat),
            forall |k:int| 0<=k<i ==> #[trigger] data[k]!=0,
        decreases data.len()-i,
    {
        proof {
            let at=choose |n:int|0<=n<data.len() && #[trigger] data[n]==0;
            assert(at>=i);
        }
        let c=unsafe{observe(p,i,Ghost(data))};
        if c==0 {
            let plan=build_mode(first,opts);
            proof {
                assert(exists |n:int| 0<=n<data.len() && #[trigger] data[n]==0 &&
                    (forall |k:int| 0<=k<n ==> #[trigger] data[k]!=0) &&
                    correct_mode(plan,data[0],permissive_options(data,n as nat))) by {
                    assert(data[i as int]==0);
                };
            }
            return plan;
        }
        let bit=match c{b'+'=>MODE_PLUS,b'e'=>MODE_CLOEXEC,b'x'=>MODE_EXCLUSIVE,_=>0};
        proof {
            assert(opt_byte(data[i as int]).unwrap_or(0)==bit);
            assert forall |k:int|0<=k<i+1 implies #[trigger] data[k]!=0 by {
                if k==i as int {assert(data[k]==c);}
            }
        }
        opts|=bit;
        i+=1;
    }
}

#[inline(always)]
pub(super) unsafe fn cookie_mode_scan(p:*const u8,Ghost(data):Ghost<Seq<u8>>) -> (r:Option<u8>)
    requires terminated(data),data.len()<=isize::MAX,
    ensures
        r.is_some()==(data[0]==b'r'||data[0]==b'w'||data[0]==b'a'),
        r.is_some() ==> exists |i:int| 1<=i<data.len() && #[trigger] data[i]==0 &&
            (forall |k:int| 0<=k<i ==> #[trigger] data[k]!=0) &&
            r.unwrap()==(if permissive_options(data,i as nat) & MODE_PLUS!=0 {3u8}
                else if data[0]==b'r' {RD} else {WR}),
{
    let first=unsafe{observe(p,0,Ghost(data))};
    if first!=b'r' && first!=b'w' && first!=b'a' { return None; }
    let plan=unsafe{raw_mode_flags(p,Ghost(data))};
    proof {
        let j=choose |i:int| 0<=i<data.len() && #[trigger] data[i]==0 &&
            (forall |k:int| 0<=k<i ==> #[trigger] data[k]!=0) &&
            correct_mode(plan,data[0],permissive_options(data,i as nat));
        assert(j!=0);
        assert(exists |i:int| 1<=i<data.len() && #[trigger] data[i]==0 &&
            (forall |k:int| 0<=k<i ==> #[trigger] data[k]!=0) &&
            plan.access==(if permissive_options(data,i as nat) & MODE_PLUS!=0 {3u8}
                else if data[0]==b'r' {RD} else {WR})) by {
            assert(data[j]==0);
        };
    }
    Some(plan.access)
}

pub open spec fn mode_opts(data:Seq<u8>,i:nat)->u8
    decreases i
{
    if i<=1 {0} else {
        mode_opts(data,(i-1) as nat) | opt_byte(data[i-1]).unwrap_or(0)
    }
}

#[inline(always)]
pub unsafe fn mode_scan(p:*const u8,Ghost(data):Ghost<Seq<u8>>) -> (r:Option<ModePlan>)
    requires terminated(data),data.len()<=isize::MAX,
    ensures r.is_some() ==> exists |i:int| 1<=i<data.len() &&
        #[trigger] data[i]==0 &&
        (forall |k:int| 1<=k<i ==> opt_byte(#[trigger] data[k]).is_some()) &&
        correct_mode(r.unwrap(),data[0],mode_opts(data,i as nat)),
{
    proof {
        let at=choose |n:int|0<=n<data.len() && #[trigger] data[n]==0;
        assert(at>=0);
    }
    let first=unsafe{observe(p,0,Ghost(data))};
    if first!=b'r' && first!=b'w' && first!=b'a' {return None}
    let mut i=1;
    let mut opts=0u8;
    loop
        invariant terminated(data),data.len()<=isize::MAX,1<=i<=data.len(),
            first==data[0],first==b'r'||first==b'w'||first==b'a',
            opts==mode_opts(data,i as nat),
            forall |k:int| 1<=k<i ==> opt_byte(#[trigger] data[k]).is_some(),
        decreases data.len()-i,
    {
        proof {
            if i==data.len() {
                let at=choose |n:int|0<=n<data.len() && #[trigger] data[n]==0;
                if at==0 {assert(data[0]!=0);}
                else{assert(opt_byte(data[at]).is_some());}
            }
        }
        let c=unsafe{observe(p,i,Ghost(data))};
        if c==0 {
            let plan=build_mode(first,opts);
            proof{
                assert(exists |pos:int| 1<=pos<data.len() && #[trigger] data[pos]==0 &&
                    (forall |k:int|1<=k<pos ==> opt_byte(#[trigger] data[k]).is_some()) &&
                    correct_mode(plan,data[0],mode_opts(data,pos as nat))) by {
                    assert(i<data.len());
                };
            }
            return Some(plan)
        }
        let bit=match c{b'b'=>0,b'+'=>MODE_PLUS,b'e'=>MODE_CLOEXEC,b'x'=>MODE_EXCLUSIVE,_=>return None};
        proof{
            assert(opt_byte(data[i as int])==Some(bit));
            assert forall |k:int| 1<=k<i+1 implies opt_byte(#[trigger] data[k]).is_some()
                by { if k==i as int { assert(data[k]==c); } }
        }
        opts |= bit;
        i+=1;
    }
}

#[verifier::external_body]
#[inline(always)]
fn read_char(f:*const u8) -> (r:(i32,bool))
    ensures -1<=r.0<=255
{
    unsafe{super::streams::read_char_and_eof(&*f.cast::<super::streams::File>())}
}

#[verifier::external_body]
#[inline(always)]
unsafe fn store_byte(dst:*mut u8,i:usize,cap:usize,b:u8)
    requires i<cap, cap<=isize::MAX
{
    let _ = cap;
    // The C caller supplies a valid writable object of at least cap bytes.
    unsafe{dst.add(i).write(b)}
}

// The native helper uses verified lines_math::line_window + delimiter_span;
// attach the checked bounds to its actual physical buffer/cursor effect.
#[verifier::external_body]
#[inline(always)]
unsafe fn cached_line(dst:*mut u8,i:usize,cap:usize,f:*const u8)->(r:(usize,bool))
    requires 2<=cap<=isize::MAX,i<cap-1
    ensures i as int+r.0<cap, r.1 ==> r.0>0
{
    unsafe{super::streams::read_cached_line(&*f.cast::<super::streams::File>(),dst,i,cap)}
}

#[inline(always)]
pub unsafe fn read_line(dst:*mut u8,cap:usize,f:*const u8)->(r:Option<usize>)
    requires 2<=cap<=isize::MAX,
    ensures r.is_some() ==> r.unwrap()<cap,
{
    let mut i=0;
    while i<cap-1
        invariant 2<=cap<=isize::MAX,i<=cap-1,
        decreases cap-1-i,
    {
        let (count,found)=unsafe{cached_line(dst,i,cap,f)};
        if count!=0 {
            i+=count;
            if found {break}
            continue;
        }
        let (b,eof)=read_char(f);
        if b<0 {
            if i==0 || !eof {return None}
            break;
        }
        unsafe{store_byte(dst,i,cap,b as u8)}
        i+=1;
        if b==10 {break}
    }
    unsafe{store_byte(dst,i,cap,0)};
    Some(i)
}
}
