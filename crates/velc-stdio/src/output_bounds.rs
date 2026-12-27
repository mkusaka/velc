//! Checked output arithmetic shared by actual production Rust render paths.
//! Actual caller destination validity and physical copy are FFI trust boundaries.
#[cfg(verus_keep_ghost)]
use super::buffer::part;
use super::buffer::{Buffer, Bytes, at, store, wanted};
#[cfg(verus_keep_ghost)]
use super::caller::pointing;
use super::caller::{Text, head, length, prefix};
use super::lines_math::{delimiter_span, line_window};
use super::streams::File;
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
    // Each copy divides by a constant.
    if base == 10 { digits_in(raw,10,upper,emit_zero) }
    else if base == 16 { digits_in(raw,16,upper,emit_zero) }
    else { digits_in(raw,8,upper,emit_zero) }
}

#[inline(always)]
fn digits_in(raw:u64,base:u64,upper:bool,emit_zero:bool) -> (r:([u8;24],usize))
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

#[inline(always)]
#[allow(clippy::manual_range_contains)] // Explicit predicates for solver-visible branch.
pub(super) fn decimal_scan(text:&Text<'_,u8>) -> (r:Option<(usize,usize)>)
    ensures
        r.is_some() ==> {
            let data=text.whole();
            let (n,value)=r.unwrap();
            n<data.len() && !decimal_byte(data[n as int]) &&
            (forall |i:int| 0<=i<n ==> decimal_byte(#[trigger] data[i])) &&
            value as int==decimal_value(data,n as nat) && value<=MAX
        },
        r.is_none() ==> exists |n:int| 1<=n<=text.whole().len() &&
            (forall |i:int| 0<=i<n ==> decimal_byte(#[trigger] text.whole()[i])) &&
            #[trigger] decimal_value(text.whole(),n as nat)>MAX,
{
    let ghost data=text.whole();
    let mut i=0;
    let mut value=0;
    loop
        invariant
            data==text.whole(), data.last()==0, data.len()>0,
            i<=data.len(), value<=MAX,
            value as int==decimal_value(data,i as nat),
            forall |k:int| 0<=k<i ==> decimal_byte(#[trigger] data[k]),
        decreases data.len()-i,
    {
        proof { if i==data.len() { assert(decimal_byte(data[data.len()-1])); } }
        let b=text.look(i);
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

/// The length of a string, but at most `limit`. No byte behind that is read.
///
/// # Safety
/// As for `caller::prefix`.
#[inline(always)]
pub(super) unsafe fn str_len(p:*const u8,limit:usize) -> (r:usize)
    requires limit==0 || pointing(p as *mut u8),
    ensures r<=limit,
{
    let (n,cells)=unsafe{prefix(p,limit)};
    length(p,limit,n,cells)
}

}

verus! {

#[inline(always)]
pub fn io_count(size:usize,count:usize)->(r:Option<usize>)
    ensures r.is_some() <==> size as int * count <= isize::MAX,
            r.is_some() ==> r.unwrap() as int == size as int * count,
{
    let max=isize::MAX as usize;
    if max as u64==i64::MAX as u64 && size<0x8000_0000 && count<0x8000_0000 {
        // The common case without a division.
        assert(0 <= size as int * count <= 0x3fff_ffff_0000_0001) by(nonlinear_arith)
            requires 0<=size<=0x7fff_ffff, 0<=count<=0x7fff_ffff;
        Some(size*count)
    } else if size==0 {
        assert(size as int * count == 0) by(nonlinear_arith) requires size==0;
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

/// The plan of a whole mode string.
pub open spec fn mode_of(r:ModePlan,data:Seq<u8>)->bool {
    exists |i:int| 0<=i<data.len() && #[trigger] data[i]==0 &&
        (forall |k:int| 0<=k<i ==> #[trigger] data[k]!=0) &&
        correct_mode(r,data[0],permissive_options(data,i as nat))
}

#[inline(always)]
pub(super) fn raw_mode_flags(text:&Text<'_,u8>) -> (r:ModePlan)
    ensures mode_of(r,text.whole()),
{
    let ghost data=text.whole();
    let first=text.look(0);
    let mut i=0usize;
    let mut opts=0u8;
    loop
        invariant data==text.whole(),data.last()==0,data.len()>0,0<=i<=data.len(),
            first==data[0],opts==permissive_options(data,i as nat),
            forall |k:int| 0<=k<i ==> #[trigger] data[k]!=0,
        decreases data.len()-i,
    {
        proof { if i==data.len() { assert(data[data.len()-1]!=0); } }
        let c=text.look(i);
        if c==0 {
            let plan=build_mode(first,opts);
            proof {
                assert(data[i as int]==0);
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

/// The first byte decides whether a mode is valid. As in the reference that
/// includes an empty mode, and unknown letters are ignored.
#[allow(clippy::manual_range_patterns)]
#[inline(always)]
pub(super) fn mode_scan(text:&Text<'_,u8>) -> (r:Option<ModePlan>)
    ensures
        r.is_some()==({let c=text.whole()[0]; c==b'r'||c==b'w'||c==b'a'||c==0}),
        r.is_some() ==> mode_of(r.unwrap(),text.whole()),
{
    let first=text.look(0);
    if first!=b'r' && first!=b'w' && first!=b'a' && first!=0 { return None; }
    Some(raw_mode_flags(text))
}

/// Verified code sees nothing of a stream but its buffer and its bytes.
#[cfg(verus_keep_ghost)]
#[verifier::external_type_specification]
#[verifier::external_body]
pub(super) struct ExFile(File);

/// The buffer of a stream.
///
/// # Safety
/// As for `File::buffer`.
#[verifier::external_body]
#[inline(always)]
#[allow(clippy::mut_from_ref)]
pub(super) unsafe fn buffer_of(f:&File)->(r:&mut Buffer) {
    // SAFETY: the same contract.
    unsafe{f.buffer()}
}

/// The next byte, or -1 and whether that is the end of the file.
#[verifier::external_body]
#[inline(always)]
pub(super) fn read_char(f:&File) -> (r:(i32,bool))
    ensures -1<=r.0<=255
{
    super::streams::read_char_and_eof(f)
}

/// There is no newline between these addresses.
pub(super) open spec fn plain(bytes:Bytes,from:int,to:int)->bool {
    forall |a:int| from<=a<to ==> (#[trigger] bytes.at[a]).value()!=10
}

/// The start of a line with values became longer.
proof fn grown(old:Bytes,new:Bytes,p:*mut u8,low:int,i:int,j:int,cap:int)
    requires
        old.holds(p,low,low+cap),old.filled(low,low+i),0<=i<=j<=cap,
        new.stored(old,low+i,low+j),new.filled(low+i,low+j),
    ensures
        new.holds(p,low,low+cap),new.filled(low,low+j),
        plain(old,low,low+i) ==> plain(new,low,low+i),
{
    assert forall |a:int| low<=a<low+cap implies
        #[trigger] new.at.dom().contains(a) && new.at[a].ptr()==old.at[a].ptr() by {
        assert(old.at.dom().contains(a));
    }
    assert forall |a:int| low<=a<low+i implies (#[trigger] new.at[a])==old.at[a] by {
        assert(old.at.dom().contains(a));
        assert(new.at.dom().contains(a));
    }
}

/// Moves unread bytes to element `i` of a line of `cap` elements: through the
/// first newline, or as many as there are and fit in front of a zero. Tells
/// how many, and whether the last is a newline.
///
/// # Safety
/// The caller has the stream.
#[inline(always)]
unsafe fn cached_line(dst:*mut u8,i:usize,cap:usize,f:&File,Tracked(line):Tracked<Bytes>)
    ->(r:(usize,bool,Tracked<Bytes>))
    requires
        i+1<cap,dst@.addr+cap<=usize::MAX,line.holds(dst,dst@.addr as int,dst@.addr+cap),
    ensures
        i+r.0<cap,r.1 ==> r.0>0 && r.2@.at[dst@.addr+i+r.0-1].value()==10,
        r.2@.stored(line,dst@.addr+i,dst@.addr+i+r.0),
        r.2@.filled(dst@.addr+i,dst@.addr+i+r.0),
        plain(r.2@,dst@.addr+i,dst@.addr+i+r.0-(if r.1 {1int} else {0})),
{
    broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
    // SAFETY: the window is not used when `take` changes it.
    let buffer=unsafe{buffer_of(f)};
    let window=buffer.peek();
    let n=line_window(0,window.len(),i,cap);
    let ghost all=window@;
    let window=head(window,n);
    let ghost part_of=window@;
    let (n,found)=delimiter_span(window,b'\n');
    let to=at(dst,i);
    proof { part(line,dst,dst@.addr as int,dst@.addr+cap,dst@.addr+i,n as int); }
    // SAFETY: the bytes from `i` on, which the caller gives.
    let (n,Tracked(line))=unsafe{buffer.take(to,n,Tracked(line))};
    proof {
        let base=dst@.addr+i;
        assert forall |a:int| base<=a<base+n implies (#[trigger] line.at[a]).value()==part_of[a-base] by {
            assert(line.text(base,base+n)[a-base]==all.take(n as int)[a-base]);
        }
    }
    (n,found,Tracked(line))
}

/// Reads a line with its newline and a zero behind it. None if there is no
/// byte, or if the stream failed.
///
/// # Safety
/// The caller has the stream, and `cap` bytes at `dst` that nobody else uses.
#[inline(always)]
pub(super) unsafe fn read_line(dst:*mut u8,cap:usize,f:&File)->(r:(Option<usize>,Tracked<Bytes>))
    requires 2<=cap,
    ensures match r.0 {
        Some(n)=>0<n<cap && r.1@.filled(dst@.addr as int,dst@.addr+n+1)
            && r.1@.at[dst@.addr+n].value()==0
            && plain(r.1@,dst@.addr as int,dst@.addr+n-1),
        None=>true,
    },
{
    broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
    // SAFETY: the array of the caller.
    let Tracked(mut line)=unsafe{wanted(dst,cap)};
    let mut i=0;
    let ghost low=dst@.addr as int;
    while i<cap-1
        invariant_except_break
            plain(line,low,low+i),
        invariant
            2<=cap,i<=cap-1,low==dst@.addr,low+cap<=usize::MAX,
            line.holds(dst,low,low+cap),line.filled(low,low+i),
        ensures
            0<i,
            plain(line,low,low+i-1),
        decreases cap-1-i,
    {
        // SAFETY: the caller has the stream.
        let (count,found,Tracked(now))=unsafe{cached_line(dst,i,cap,f,Tracked(line))};
        proof {
            grown(line,now,dst,low,i as int,i+count,cap as int);
            line=now;
        }
        if count!=0 {
            i+=count;
            if found {break}
            continue;
        }
        let (b,eof)=read_char(f);
        if b<0 {
            if i==0 || !eof {return (None,Tracked(line));}
            break;
        }
        proof { part(line,dst,low,low+cap,low+i,1); }
        let ghost before=line;
        store(at(dst,i),b as u8,Tracked(&mut line));
        proof { grown(before,line,dst,low,i as int,i+1,cap as int); }
        i+=1;
        if b==10 {break}
    }
    proof { part(line,dst,low,low+cap,low+i,1); }
    store(at(dst,i),0,Tracked(&mut line));
    (Some(i),Tracked(line))
}
}
