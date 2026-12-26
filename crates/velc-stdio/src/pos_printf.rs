//! Positional conversions for the narrow printf family. Planning performs
//! zero va_arg reads and writes no bytes until the argument map is complete.
use super::{
    EINVAL, EOVERFLOW, Input, Out, Res, Spec, VaList, literal, scan_flags, scan_length,
    scan_literal, star_width, str_len,
};
use crate::format_grammar::{BIG_L, H, HH, J, L, LEFT, LL, PLAIN, T, Z};
use crate::vararg_verified::narrow;
use vstd::prelude::*;

verus! {

const MAX_POSITION: usize = 9;
const UNUSED: u8 = 0;
const INT: u8 = 1;
const UINT: u8 = 2;
const SHORT: u8 = 3;
const USHORT: u8 = 4;
const SCHAR: u8 = 5;
const UCHAR: u8 = 6;
const LONG: u8 = 7;
const ULONG: u8 = 8;
const LLONG: u8 = 9;
const ULLONG: u8 = 10;
const STRING: u8 = 11;
const ADDRESS: u8 = 12;
const DOUBLE: u8 = 13;
const EXTENDED: u8 = 14;
const COUNT8: u8 = 15;
const COUNT16: u8 = 16;
const COUNT32: u8 = 17;
const COUNT64: u8 = 18;
const COUNTLL: u8 = 19;
const WSTRING: u8 = 20;
const MESSAGE: u8 = 21;

#[allow(clippy::manual_range_contains)]
fn digit_pos(b:u8)->(r:Option<usize>)
    ensures r.is_some()==(b'1'<=b<=b'9'),
        r.is_some() ==> 1<=r.unwrap()<=9 && r.unwrap() as int==b as int-b'0',
{
    if b'1'<=b && b<=b'9' {Some((b-b'0') as usize)} else {None}
}

fn mask_slot(i:usize)->(r:u16)
    requires 1<=i<=9,
    ensures r==1u16<<(i-1), 0<r<=256,
{
    let b=1u16<<(i-1);
    assert(0<b<=256) by(bit_vector) requires 1<=i<=9,b==1u16<<(sub(i,1usize));
    b
}

fn complete(kinds:&[u8],top:usize)->(r:bool)
    requires kinds.len()==10,1<=top<=9,
    ensures r==(forall|i:int|1<=i<=9 ==> (#[trigger] kinds@[i]!=UNUSED) == (i<=top)),
{
    if kinds.len()!=10 {return false;}
    let mut i=1;
    while i<10
        invariant 1<=i<=10,kinds.len()==10,1<=top<=9,
            forall|j:int|1<=j<i ==> (#[trigger] kinds@[j]!=UNUSED) == (j<=top),
        decreases 10-i,
    {
        if (kinds[i]!=UNUSED)!=(i<=top) {return false;}
        i+=1;
    }
    true
}

/// Two conversions can share an argument that is read in the same way.
fn kind_match(old:u8,new:u8)->(r:bool)
    requires UNUSED<new<MESSAGE,
    ensures r==(old==UNUSED||lane_of(old)==lane_of(new)),
{old==UNUSED||lane(old)==lane(new)}

fn exact_prefix(mask:u16,top:usize)->(r:bool)
    requires 1<=top<=9,
    ensures r==(mask==(1u16<<top)-1),
{
    let limit=1u16<<top;
    assert(limit>=2) by(bit_vector) requires 1<=top<=9,limit==1u16<<top;
    mask==limit-1
}

#[inline(always)]
fn register(kinds:&mut [u8],mask:u16,top:usize,i:usize,kind:u8)->(r:Option<(u16,usize)>)
    requires old(kinds).len()==10, 1<=i<=9, 0<kind<MESSAGE,top<=9,
    ensures final(kinds).len()==10,
        r.is_some()==(old(kinds)@[i as int]==UNUSED||lane_of(old(kinds)@[i as int])==lane_of(kind)),
        r.is_some() ==> {
            let (bits,high)=r.unwrap();
            &&& bits==mask|(1u16<<(i-1))
            &&& high==if top>i {top}else{i}
        },
        forall|j:int|0<=j<10 ==> #[trigger] final(kinds)@[j] ==
            if r.is_some() && j==i {kind} else {old(kinds)@[j]},
{
    if i >= kinds.len() {return None;}
    if !kind_match(kinds[i],kind) {return None;}
    kinds[i]=kind;
    Some((mask|mask_slot(i),if top>i{top}else{i}))
}

spec fn lane_of(kind:u8)->u8 {
    if INT<=kind<=UCHAR {1}
    else if LONG<=kind<=ULLONG {2}
    else if kind==STRING||kind==ADDRESS||COUNT8<=kind<=WSTRING {3}
    else if kind==DOUBLE {4}
    else if kind==EXTENDED {5}
    else {0}
}
#[allow(clippy::manual_range_contains)]
fn lane(kind:u8)->(r:u8)
    ensures r<=5,r==lane_of(kind),
        (r==1)==(INT<=kind<=UCHAR),
        (r==2)==(LONG<=kind<=ULLONG),
        (r==3)==(kind==STRING||kind==ADDRESS||COUNT8<=kind<=WSTRING),
        (r==4)==(kind==DOUBLE),
        (r==5)==(kind==EXTENDED),
{
    if INT<=kind&&kind<=UCHAR{1}
    else if LONG<=kind&&kind<=ULLONG{2}
    else if kind==STRING||kind==ADDRESS||COUNT8<=kind&&kind<=WSTRING{3}
    else if kind==DOUBLE{4}
    else if kind==EXTENDED{5}
    else{0}
}

fn width_fits(w:usize,count:usize)->(r:bool)
    requires count<=2147483647,
    ensures r==(w as int+count<=2147483647),
{ w<=2147483647usize-count }

pub(super) fn stores_count(len:u8)->(r:bool)
    ensures r == matches!(len, PLAIN|HH|H|L|J|Z|T|LL|BIG_L),
{ matches!(len, PLAIN|HH|H|L|J|Z|T|LL|BIG_L) }

pub(super) fn takes_errno(c:u8,len:u8)->(r:bool)
    ensures r == (c == b'm' && len == PLAIN),
{ c == b'm' && len == PLAIN }

fn format_kind(c:u8,len:u8)->(r:u8)
    ensures r<=MESSAGE,
      (r==DOUBLE) == ((len==PLAIN||len==L) && matches!(c,b'a'|b'A'|b'e'|b'E'|b'f'|b'F'|b'g'|b'G')),
      (r==EXTENDED) == (len==BIG_L && matches!(c,b'a'|b'A'|b'e'|b'E'|b'f'|b'F'|b'g'|b'G')),
      (r==ADDRESS)==(len==PLAIN&&c==b'p'),
      (r==STRING)==(len==PLAIN&&c==b's'),
{
    match c {
        b'd'|b'i'|b'o'|b'u'|b'x'|b'X' => {
            let signed=c==b'd'||c==b'i';
            match len {
                PLAIN=>if signed{INT}else{UINT},
                H=>if signed{SHORT}else{USHORT},
                HH=>if signed{SCHAR}else{UCHAR},
                L|J|Z|T=>if signed{LONG}else{ULONG},
                LL=>if signed{LLONG}else{ULLONG},
                _=>UNUSED,
            }
        }
        b'n'=>match len {
            PLAIN=>COUNT32, HH=>COUNT8, H=>COUNT16,
            L|J|Z|T|BIG_L=>COUNT64, LL=>COUNTLL, _=>UNUSED,
        },
        b'm' if takes_errno(c,len)=>MESSAGE,
        b'c' if len==PLAIN=>INT,
        b'c' if len==L=>UINT,
        b'C' if len==PLAIN=>UINT,
        b's' if len==PLAIN=>STRING,
        b's' if len==L=>WSTRING,
        b'S' if len==PLAIN=>WSTRING,
        b'p' if len==PLAIN=>ADDRESS,
        b'a'|b'A'|b'e'|b'E'|b'f'|b'F'|b'g'|b'G'=>
            if len==BIG_L {EXTENDED}
            else if len==PLAIN||len==L {DOUBLE}
            else {UNUSED},
        _=>UNUSED,
    }
}

}

#[derive(Clone, Copy)]
enum Field {
    Literal(usize),
    Star(Option<usize>),
    Overflow,
}

struct Directive {
    pos: Option<usize>,
    flags: u8,
    width: Field,
    prec: Option<Field>,
    len: u8,
    conv: u8,
}

pub(super) type Plan = [u8; MAX_POSITION + 1];

#[derive(Clone, Copy)]
enum Value {
    Unused,
    Word(u64),
    Pointer(*const u8),
    Float(u64),
    Extended(super::Significand, u16),
}

pub(super) fn has_dollar(fmt: *const u8) -> bool {
    // Use the same terminating-string contract as the existing renderer.
    unsafe extern "C" {
        fn strchr(p: *const u8, c: i32) -> *const u8;
    }
    !unsafe { strchr(fmt, i32::from(b'$')) }.is_null()
}

fn position(input: &mut Input, saw: &mut bool) -> Result<Option<usize>, i32> {
    let mut look = Input(input.0);
    let first = look.peek();
    if !first.is_ascii_digit() {
        return Ok(None);
    }
    look.pop();
    let single = !look.peek().is_ascii_digit();
    if !single {
        while look.peek().is_ascii_digit() {
            look.pop();
        }
    }
    if look.peek() != b'$' {
        return Ok(None);
    }
    *saw = true;
    if !single {
        return Err(EINVAL);
    }
    let i = digit_pos(first).ok_or(EINVAL)?;
    look.pop();
    input.0 = look.0;
    Ok(Some(i))
}

fn field(input: &mut Input, saw: &mut bool, precision: bool) -> Result<Field, i32> {
    if input.peek() == b'*' {
        input.pop();
        Ok(Field::Star(position(input, saw)?))
    } else {
        match input.number() {
            Ok(v) => Ok(Field::Literal(v)),
            Err(e) if precision && e == EOVERFLOW => {
                input.digits();
                Ok(Field::Overflow)
            }
            Err(e) => Err(e),
        }
    }
}

fn directive(input: &mut Input, saw: &mut bool) -> Result<Directive, i32> {
    let pos = position(input, saw)?;
    let (used, flags) = unsafe { scan_flags(input.0, Ghost::assume_new()) };
    input.0 = unsafe { input.0.add(used) };
    let width = field(input, saw, false)?;
    let prec = if input.peek() == b'.' {
        input.pop();
        Some(field(input, saw, true)?)
    } else {
        None
    };
    let (used, len) = unsafe { scan_length(input.0, Ghost::assume_new()) };
    input.0 = unsafe { input.0.add(used) };
    Ok(Directive {
        pos,
        flags,
        width,
        prec,
        len,
        conv: input.pop(),
    })
}

/// Checks a format up to the first conversion that takes an argument, which
/// the reference does before it writes anything.
pub(super) fn preflight(fmt: *const u8) -> Res {
    let mut input = Input(fmt);
    loop {
        match input.pop() {
            0 => return Ok(()),
            b'%' if input.peek() == b'%' => {
                input.pop();
            }
            b'%' => {
                let d = directive(&mut input, &mut false)?;
                match format_kind(d.conv, d.len) {
                    UNUSED => return Err(EINVAL),
                    MESSAGE => {}
                    _ => return Ok(()),
                }
            }
            _ => {}
        }
    }
}

/// Whether the conversion takes a precision that is too large as none at all.
pub(super) fn ignores_overflow(conv: u8) -> bool {
    matches!(conv, b'c' | b'C' | b's' | b'S' | b'm' | b'n')
}

fn mark(kinds: &mut Plan, mask: &mut u16, top: &mut usize, i: Option<usize>, kind: u8) -> Res {
    let i = i.ok_or(EINVAL)?;
    let (bits, high) = register(kinds, *mask, *top, i, kind).ok_or(EINVAL)?;
    *mask = bits;
    *top = high;
    Ok(())
}

pub(super) fn plan(fmt: *const u8) -> Result<Option<Plan>, i32> {
    let mut input = Input(fmt);
    let mut saw = false;
    let mut top = 0;
    let mut mask = 0;
    let mut kinds = [UNUSED; MAX_POSITION + 1];
    let mut err = None;
    while input.peek() != 0 {
        if input.pop() != b'%' {
            continue;
        }
        if input.peek() == b'%' {
            input.pop();
            continue;
        }
        let ds = match directive(&mut input, &mut saw) {
            Ok(d) => d,
            Err(e) => return if saw { Err(err.unwrap_or(e)) } else { Ok(None) },
        };
        let r = (|| {
            let kind = format_kind(ds.conv, ds.len);
            if kind == UNUSED {
                return Err(EINVAL);
            }
            for f in [Some(ds.width), ds.prec] {
                if let Some(Field::Star(pos)) = f {
                    mark(&mut kinds, &mut mask, &mut top, pos, INT)?;
                }
            }
            if kind == MESSAGE {
                if ds.pos.is_some() {
                    Err(EINVAL)
                } else {
                    Ok(())
                }
            } else {
                mark(&mut kinds, &mut mask, &mut top, ds.pos, kind)
            }
        })();
        if err.is_none() {
            err = r.err();
        }
    }
    if !saw {
        return Ok(None);
    }
    if let Some(e) = err {
        return Err(e);
    }
    if top == 0 || !exact_prefix(mask, top) || !complete(&kinds, top) {
        return Err(EINVAL);
    }
    Ok(Some(kinds))
}

fn values(args: &mut VaList, plan: Plan) -> Result<[Value; MAX_POSITION + 1], i32> {
    let mut out = [Value::Unused; MAX_POSITION + 1];
    for (&kind, slot) in plan.iter().zip(out.iter_mut()).skip(1) {
        *slot = match lane(kind) {
            0 if kind == UNUSED => break,
            1 => Value::Word(args.int()? as u32 as u64),
            2 => Value::Word(args.word()?),
            3 => Value::Pointer(args.pointer()?),
            4 => Value::Float(args.double_bits()?),
            5 => {
                let (sig, se) = args.long_double_bits();
                Value::Extended(sig, se)
            }
            _ => return Err(EINVAL),
        };
    }
    Ok(out)
}

fn selected(values: &[Value; MAX_POSITION + 1], pos: Option<usize>) -> Result<Value, i32> {
    values.get(pos.ok_or(EINVAL)?).copied().ok_or(EINVAL)
}

fn width_precision(values: &[Value; MAX_POSITION + 1], f: Field) -> Result<i32, i32> {
    match f {
        Field::Literal(v) => i32::try_from(v).map_err(|_| EOVERFLOW),
        Field::Overflow => Err(EOVERFLOW),
        Field::Star(p) => match selected(values, p)? {
            Value::Word(v) => Ok(v as i32),
            _ => Err(EINVAL),
        },
    }
}

pub(super) fn save_count(ptr: *const u8, len: u8, count: usize) -> Res {
    // A correctly typed, writable C %n argument is a precondition.
    // Stage-one classification rejects reusing the same index with a
    // different pointer type. Never dereference on preflight failure.
    unsafe {
        match len {
            HH => ptr.cast_mut().write(count as u8),
            H => ptr.cast_mut().cast::<u16>().write(count as u16),
            PLAIN => ptr.cast_mut().cast::<i32>().write(count as i32),
            L | LL | J | Z | T => ptr.cast_mut().cast::<u64>().write(count as u64),
            // The reference takes the pointer and stores nothing.
            BIG_L => {}
            _ => return Err(EINVAL),
        }
    }
    Ok(())
}

pub(super) fn message() -> *const u8 {
    unsafe extern "C" {
        fn strerror(e: i32) -> *const u8;
    }
    unsafe { strerror(*super::__errno_location()) }
}

pub(super) fn render(out: &mut Out<'_>, fmt: *const u8, args: &mut VaList, plan: Plan) -> Res {
    let values = values(args, plan)?;
    let mut input = Input(fmt);
    loop {
        let (n, delimiter) = unsafe { scan_literal(input.0, Ghost::assume_new()) };
        if literal(out, &mut input, n)? {
            continue;
        }
        if delimiter == 0 {
            return Ok(());
        }
        input.pop();
        let d = directive(&mut input, &mut true)?;
        out.check()?;
        let (width, left) = star_width(width_precision(&values, d.width)?).ok_or(EOVERFLOW)?;
        let prec = match d.prec {
            Some(Field::Overflow) if ignores_overflow(d.conv) => None,
            Some(f) => usize::try_from(width_precision(&values, f)?).ok(),
            None => None,
        };
        if let Some(p) = prec
            && matches!(
                d.conv,
                b'd' | b'i'
                    | b'o'
                    | b'u'
                    | b'x'
                    | b'X'
                    | b'p'
                    | b'f'
                    | b'F'
                    | b'e'
                    | b'E'
                    | b'a'
                    | b'A'
            )
            && !width_fits(p, out.len)
        {
            return Err(EOVERFLOW);
        }
        let sp = Spec {
            flags: d.flags | if left { LEFT } else { 0 },
            width,
            prec,
            len: d.len,
            conv: d.conv,
        };
        if sp.conv != b'n' && !width_fits(width, out.len) {
            return Err(EOVERFLOW);
        }
        let arg = if d.conv == b'm' {
            Value::Pointer(message())
        } else {
            selected(&values, d.pos)?
        };
        let wide = super::narrow_wide::route(sp.conv, sp.len);
        match arg {
            Value::Word(v) if wide == 1 => super::narrow_wide::character(&sp, out, v as i32)?,
            Value::Pointer(p) if wide == 2 => super::narrow_wide::string(&sp, out, p.cast())?,
            Value::Word(v) if d.conv == b'c' => sp.pad_word(out, &(v as u8), 1)?,
            Value::Word(v) => sp.integer(out, narrow(sp.len, v, matches!(sp.conv, b'd' | b'i')))?,
            Value::Pointer(p) if d.conv == b'n' => save_count(p, d.len, out.len)?,
            Value::Pointer(p) if d.conv == b'p' => sp.integer(out, p.expose_provenance() as u64)?,
            Value::Pointer(p) => {
                let s = if p.is_null() {
                    c"(null)".as_ptr().cast()
                } else {
                    p
                };
                let n = unsafe { str_len(s, sp.prec.unwrap_or(usize::MAX)) };
                sp.pad_word(out, s, n)?;
            }
            Value::Float(v) => sp.floating(out, v, true)?,
            Value::Extended(sig, se) => sp.floating80(out, sig, se)?,
            Value::Unused => return Err(EINVAL),
        }
    }
}
