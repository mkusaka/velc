#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
use core::ffi::{c_char, c_long, c_void};
use core::ptr::null;
use vstd::prelude::*;

#[repr(C)]
#[derive(Clone, Copy)]
struct Tm {
    sec: i32,
    min: i32,
    hour: i32,
    mday: i32,
    mon: i32,
    yr: i32,
    wday: i32,
    yday: i32,
    dst: i32,
    off: c_long,
    zone: *const c_char,
}

unsafe extern "C" {
    fn __velc_current_zone_name(p: *const c_char) -> *const c_char;
    fn timegm(tm: *mut Tm) -> c_long;
    fn __errno_location() -> *mut i32;
}
verus! {
fn slot(used:usize,n:usize)->(r:Option<usize>)
    ensures match r {Some(k)=>k==used&&k<n,None=>used>=n},
{ if used<n {Some(used)} else {None} }
fn terminator(used:usize,n:usize)->(r:Option<usize>)
    ensures match r {Some(k)=>k<n&&k<=used&&(used<n ==> k==used),None=>n==0},
{ if n==0 {None} else if used<n {Some(used)} else {Some(n-1)} }
fn next_used(used:usize,n:usize)->(r:(usize,bool))
    requires used<n
    ensures r.0 as int==used as int+1, r.0<=n, r.1==(r.0<n)
{ (used+1,used+1<n) }
fn format_result(used:usize,n:usize,complete:bool)->(r:usize)
    ensures r==if complete&&used<n {used}else{0usize},
        r>0 ==> r<n
{ if complete&&used<n {used}else{0} }
spec fn role(b:int)->int {
    if b==0 {0} else if b==45||b==95||b==48 {1} else if b==43||48<=b<=57 {2}
    else if b==69||b==79 {3} else {4}
}
fn classify(b:u8)->(r:u8) ensures r==role(b as int) {
    if b==0 {0} else if b==45||b==95||b==48 {1}
    else if b==43||(48..=57).contains(&b) {2} else if b==69||b==79 {3} else {4}
}
fn width_digit(b:u8)->(r:bool) ensures r==(48<=b<=57) { (48..=57).contains(&b) }
#[allow(clippy::question_mark)] // keep checked arithmetic branches explicit for Verus
fn width_step(w:usize,d:u8)->(r:Option<usize>)
    requires 48<=d<=57,
    ensures match r {Some(k)=>k as int==w as int*10+d as int-48,
        None=>w as int*10+d as int-48>usize::MAX},
{
    let Some(m)=w.checked_mul(10)else{return None;};
    m.checked_add((d-48) as usize)
}
fn year_pad(width:usize,len:usize,digits:usize,is_century:bool,negative:bool,plus:bool)->(plan:(u8,usize))
    requires width>0,digits<=len,
    ensures plan.0==if negative {45u8} else if plus&&digits as int+(if width>=len {width as int}else{len as int})-len
        >=if is_century {3int}else{5int} {43u8}else{0u8},
      plan.1 as int==(if width>=len {width as int}else{len as int})-(if plan.0!=0 {1int}else{0int}),
{
    let width=if width>=len {width}else{len};
    let sign=if negative {45} else if plus&&digits+(width-len)>=if is_century {3}else{5}{43}else{0};
    (sign,if sign!=0{width-1}else{width})
}

fn digit_step(n:u64)->(out:(u64,u8))
    ensures out.0==n as int/10, out.1 as int==48+(n as int)%10,
        48<=out.1<=57,
{ (n/10,48+(n%10) as u8) }

spec fn week_rule(w:int,d:int,cur:bool,prev:bool)->int {
    let jan=(w+371-d)%7;
    let raw=(d+7-(w+6)%7)/7+(if (w+369-d)%7<=2 {1int}else{0int});
    if raw==0 {if (jan+6)%7==4||((jan+6)%7==5&&prev){53int}else{52int}}
    else if raw>=53 {if jan==4||(jan==3&&cur){53int}else{1int}}
    else {raw}
}
fn iso_week(w:i64,d:i64,cur:bool,prev:bool)->(r:i64)
    requires 0<=w<=6,0<=d<=365,
    ensures 1<=r<=53,r==week_rule(w as int,d as int,cur,prev),
{
    let w=w as u64;
    let d=d as u64;
    let j=(w+371-d)%7;
    let weekday=(w+6)%7;
    let mut k=(d+7-weekday)/7;
    if (w+369-d)%7<=2 {k+=1;}
    if k==0 {
        let dec=(j+6)%7;
        return if dec==4 || (dec==5 && prev) {53} else {52};
    }
    if k>=53 { if j==4 || (j==3 && cur) {53}else{1} } else {k as i64}
}
}

const DAYS: [&[u8]; 7] = [
    b"Sunday",
    b"Monday",
    b"Tuesday",
    b"Wednesday",
    b"Thursday",
    b"Friday",
    b"Saturday",
];
const MONTHS: [&[u8]; 12] = [
    b"January",
    b"February",
    b"March",
    b"April",
    b"May",
    b"June",
    b"July",
    b"August",
    b"September",
    b"October",
    b"November",
    b"December",
];

struct Out {
    p: *mut c_char,
    n: usize,
    u: usize,
}
impl Out {
    fn byte(&mut self, b: u8) -> bool {
        let Some(k) = slot(self.u, self.n) else {
            return false;
        };
        unsafe {
            self.p.add(k).write(b as c_char);
        }
        let (used, rest) = next_used(k, self.n);
        self.u = used;
        rest
    }
    fn bytes(&mut self, s: &[u8]) -> bool {
        for &b in s {
            if !self.byte(b) {
                return false;
            }
        }
        true
    }
    fn stop(&mut self) {
        if let Some(k) = terminator(self.u, self.n) {
            unsafe {
                self.p.add(k).write(0);
            }
        }
    }
    fn number(&mut self, value: i64, width: usize, pad: u8, force_sign: bool) -> bool {
        let mut bytes = [0; 20];
        let mut m = value.unsigned_abs();
        let mut digits = 0usize;
        for dst in &mut bytes {
            let (q, b) = digit_step(m);
            *dst = b;
            m = q;
            digits += 1;
            if m == 0 {
                break;
            }
        }
        let sign = if value < 0 {
            b'-'
        } else if force_sign {
            b'+'
        } else {
            0
        };
        let padding = if pad == b'-' {
            0
        } else {
            width.saturating_sub(digits + usize::from(sign != 0))
        };
        if pad == b'_' {
            for _ in 0..padding {
                if !self.byte(b' ') {
                    return false;
                }
            }
        }
        if sign != 0 && !self.byte(sign) {
            return false;
        }
        if pad != b'_' {
            for _ in 0..padding {
                if !self.byte(b'0') {
                    return false;
                }
            }
        }
        let Some(w) = bytes.get(..digits) else {
            return false;
        };
        for &b in w.iter().rev() {
            if !self.byte(b) {
                return false;
            }
        }
        true
    }
}
fn leap(y: i64) -> bool {
    y % 4 == 0 && (y % 100 != 0 || y % 400 == 0)
}
fn num(o: &mut Out, v: i64, w: usize, pad: u8) -> bool {
    o.number(v, w, pad, false)
}
fn expansion(o: &mut Out, t: *const Tm, c: u8, pad: u8) -> bool {
    macro_rules! field {
        ($x:ident) => {
            unsafe { (*t).$x as i64 }
        };
    }
    macro_rules! composite {
        ($s:literal) => {{
            let mut good = true;
            for pair in $s.chunks_exact(2) {
                if let [k, b] = pair {
                    if !if *k == b'%' {
                        expansion(o, t, *b, 0)
                    } else {
                        o.byte(*b)
                    } {
                        good = false;
                        break;
                    }
                }
            }
            good
        }};
    }
    match c {
        b'a' | b'A' | b'b' | b'B' | b'h' => {
            let n = if c == b'a' || c == b'A' {
                DAYS.get(field!(wday) as usize)
            } else {
                MONTHS.get(field!(mon) as usize)
            };
            match n {
                Some(s) => {
                    if c == b'A' || c == b'B' {
                        o.bytes(s)
                    } else if let Some(a) = s.get(..3) {
                        o.bytes(a)
                    } else {
                        false
                    }
                }
                None => o.byte(b'-'),
            }
        }
        b'c' => composite!(b"%a  %b  %e  %T  %Y"),
        b'x' | b'D' => composite!(b"%m /%d /%y"),
        b'F' => composite!(b"%Y -%m -%d"),
        b'R' => composite!(b"%H :%M"),
        b'T' | b'X' => composite!(b"%H :%M :%S"),
        b'r' => composite!(b"%I :%M :%S  %p"),
        b'n' => o.byte(10),
        b't' => o.byte(9),
        b'%' => o.byte(b'%'),
        b'p' => o.bytes(if field!(hour) >= 12 { b"PM" } else { b"AM" }),
        b'Y' => {
            let y = field!(yr) + 1900;
            o.number(y, 4, pad, y >= 10000)
        }
        b'y' => num(o, ((field!(yr) + 1900) % 100).abs(), 2, pad),
        b'C' => num(o, (field!(yr) + 1900) / 100, 2, pad),
        b'e' | b'd' => num(
            o,
            field!(mday),
            2,
            if c == b'e' && pad == 0 { b'_' } else { pad },
        ),
        b'H' => num(o, field!(hour), 2, pad),
        b'I' => {
            let h = field!(hour);
            num(
                o,
                if h == 0 {
                    12
                } else if h > 12 {
                    h - 12
                } else {
                    h
                },
                2,
                pad,
            )
        }
        b'j' => num(o, field!(yday) + 1, 3, pad),
        b'm' => num(o, field!(mon) + 1, 2, pad),
        b'M' => num(o, field!(min), 2, pad),
        b'S' => num(o, field!(sec), 2, pad),
        b'w' | b'u' => {
            let w = field!(wday);
            num(o, if w == 0 && c == b'u' { 7 } else { w }, 1, pad)
        }
        b'U' | b'W' | b'V' | b'g' | b'G' => {
            let w = field!(wday);
            let d = field!(yday);
            let y = field!(yr) + 1900;
            if !(0..=6).contains(&w) || !(0..=365).contains(&d) {
                return false;
            }
            if c == b'U' || c == b'W' {
                return num(
                    o,
                    (d + 7 - if c == b'U' { w } else { (w + 6) % 7 }) / 7,
                    2,
                    pad,
                );
            }
            let week = iso_week(w, d, leap(y), leap(y - 1));
            let iso = if d < 3 && week != 1 {
                y - 1
            } else if d > 360 && week == 1 {
                y + 1
            } else {
                y
            };
            if c == b'V' {
                num(o, week, 2, pad)
            } else if c == b'g' {
                num(o, iso % 100, 2, pad)
            } else {
                num(o, iso, 4, pad)
            }
        }
        b'z' => {
            if field!(dst) < 0 {
                return true;
            }
            let x = field!(off);
            o.number(x / 3600 * 100 + x % 3600 / 60, 5, b'0', true)
        }
        b'Z' => {
            if field!(dst) < 0 {
                return true;
            }
            // Resolve by identity under the timezone owner, never read a
            // foreign pointer. The returned text is immutable and interned.
            let p = unsafe { __velc_current_zone_name((*t).zone) };
            let mut i = 0;
            loop {
                let b = unsafe { p.add(i).read() } as u8;
                if b == 0 {
                    return true;
                }
                if !o.byte(b) {
                    return false;
                }
                i += 1;
            }
        }
        b's' => {
            let mut v = Tm {
                sec: field!(sec) as i32,
                min: field!(min) as i32,
                hour: field!(hour) as i32,
                mday: field!(mday) as i32,
                mon: field!(mon) as i32,
                yr: field!(yr) as i32,
                wday: 0,
                yday: 0,
                dst: 0,
                off: 0,
                zone: null(),
            };
            let errno = unsafe { __errno_location() };
            let saved = unsafe { errno.read() };
            unsafe {
                errno.write(0);
            }
            let tick = unsafe { timegm(&mut v) };
            let fail = tick == -1 && unsafe { errno.read() } != 0;
            unsafe {
                errno.write(saved);
            }
            if fail {
                return false;
            }
            if let Some(k) = tick.checked_sub(field!(off)) {
                num(o, k, 1, pad)
            } else {
                false
            }
        }
        _ => false,
    }
}

fn year_width(o: &mut Out, t: *const Tm, c: u8, pad: u8, width: usize, plus: bool) -> bool {
    let mut tmp = [0u8; 100];
    let mut part = Out {
        p: tmp.as_mut_ptr().cast(),
        n: tmp.len(),
        u: 0,
    };
    if !expansion(&mut part, t, c, pad) {
        return false;
    }
    let Some(mut content) = tmp.get(..part.u) else {
        return false;
    };
    if matches!(content.first(), Some(b'+' | b'-')) {
        let Some(x) = content.get(1..) else {
            return false;
        };
        content = x;
    }
    while content.first() == Some(&b'0') && content.get(1).is_some_and(|b| width_digit(*b)) {
        let Some(x) = content.get(1..) else {
            return false;
        };
        content = x;
    }
    let total = content.len();
    let count = content.iter().take_while(|&&x| width_digit(x)).count();
    let negative = unsafe { (*t).yr } < -1900;
    let (sign, width) = year_pad(width, total, count, c == b'C', negative, plus);
    if sign != 0 && !o.byte(sign) {
        return false;
    }
    for _ in 0..width.saturating_sub(total) {
        if !o.byte(b'0') {
            return false;
        }
    }
    o.bytes(content)
}

/// # Safety
/// Valid non-overlapping buffers, a NUL-terminated format, initialized relevant tm fields,
/// and a valid locale object from the built-in C/POSIX/C.UTF-8 domain.
/// These locale objects share the same LC_TIME text and era behavior.
/// A tm_zone pointer is inspected for identity, never dereferenced directly.
#[unsafe(no_mangle)]
unsafe extern "C" fn __strftime_l(
    dst: *mut c_char,
    n: usize,
    mut format: *const c_char,
    t: *const Tm,
    _locale: *mut c_void,
) -> usize {
    let mut o = Out { p: dst, n, u: 0 };
    while o.u < n {
        let v = unsafe { format.read() } as u8;
        if v == 0 {
            o.stop();
            return format_result(o.u, n, true);
        }
        format = unsafe { format.add(1) };
        if v != b'%' {
            if !o.byte(v) {
                break;
            }
            continue;
        }
        let mut c = unsafe { format.read() } as u8;
        let mut pad = 0;
        if classify(c) == 1 {
            pad = c;
            format = unsafe { format.add(1) };
            c = unsafe { format.read() } as u8;
        }
        let plus = c == b'+';
        if plus {
            format = unsafe { format.add(1) };
            c = unsafe { format.read() } as u8;
        }
        let mut width = 0usize;
        let mut seen = false;
        let mut overflow = false;
        while width_digit(c) {
            seen = true;
            if !overflow {
                if let Some(w) = width_step(width, c) {
                    width = w;
                } else {
                    width = usize::MAX;
                    unsafe {
                        __errno_location().write(34);
                    }
                    overflow = true;
                }
            }
            format = unsafe { format.add(1) };
            c = unsafe { format.read() } as u8;
        }
        if !matches!(c, b'C' | b'F' | b'G' | b'Y') {
            width = 0;
        } else if width == 0 && seen {
            width = 1;
        }
        if classify(c) == 3 {
            format = unsafe { format.add(1) };
            c = unsafe { format.read() } as u8;
        }
        if c == 0
            || !if width == 0 {
                expansion(&mut o, t, c, pad)
            } else {
                year_width(&mut o, t, c, pad, width, plus)
            }
        {
            break;
        }
        format = unsafe { format.add(1) };
    }
    o.stop();
    format_result(o.u, n, false)
}

core::arch::global_asm!(
    ".hidden __strftime_l",
    ".weak strftime_l",
    ".set strftime_l,__strftime_l"
);

/// # Safety
/// Same buffer and calendar preconditions as the locale-taking form. All
/// currently supported process/thread locale selections share LC_TIME data.
#[unsafe(no_mangle)]
unsafe extern "C" fn strftime(
    dst: *mut c_char,
    n: usize,
    format: *const c_char,
    t: *const Tm,
) -> usize {
    unsafe { __strftime_l(dst, n, format, t, core::ptr::null_mut()) }
}

mod wide;
