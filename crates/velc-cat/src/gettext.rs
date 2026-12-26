//! Bound-directory GNU MO messages, selected by the name of a locale category.
use super::{
    caller::{Room, at, at_mut, ended, filled, head, tail, tail_mut},
    close_file, e, err, open_file, read_into, status,
};
use core::{
    cell::Cell,
    ffi::{CStr, c_char, c_void},
    ptr::{null, null_mut},
    slice,
};
use vstd::prelude::*;
unsafe extern "C" {
    fn malloc(n: usize) -> *mut c_void;
    fn free(p: *mut c_void);
    /// Null in the C locale. Equal names share one permanent pointer.
    fn __velc_locale_name(category: i32) -> *const c_char;
}
const CATEGORIES: [&[u8]; 6] = [
    b"LC_CTYPE",
    b"LC_NUMERIC",
    b"LC_TIME",
    b"LC_COLLATE",
    b"LC_MONETARY",
    b"LC_MESSAGES",
];
#[unsafe(export_name = "__velc_gettext_lock")]
static LOCK: Lock = Lock::new();
core::arch::global_asm!(".hidden __velc_gettext_lock");
struct Gate;
impl Gate {
    fn lock() -> Self {
        LOCK.acquire();
        Self
    }
}
impl Drop for Gate {
    #[inline(always)]
    fn drop(&mut self) {
        LOCK.release();
    }
}
/// Close the lock for fork (-1), then open it in the parent (0) or child (1).
#[unsafe(no_mangle)]
extern "C" fn __velc_gettext_fork_gate(phase: i32) {
    let gate = if phase < 0 { Gate::lock() } else { Gate };
    if phase < 0 {
        core::mem::forget(gate);
    }
}
core::arch::global_asm!(".hidden __velc_gettext_fork_gate");
impl Gate {
    fn bindings(&self) -> &'static Cell<Option<&'static Binding>> {
        &HEAD.0
    }
}
/// Bindings and catalogues are never freed, and change only behind the gate. The
/// name and the directory have their zero.
struct Binding {
    prev: Option<&'static Binding>,
    name: &'static [u8],
    dir: &'static [u8],
    catalogs: Cell<Option<&'static Catalog>>,
    active: Cell<bool>,
}
/// One loaded message file. Locale names are compared by their pointer.
struct Catalog {
    next: Option<&'static Catalog>,
    locale: *const c_char,
    category: usize,
    mo: &'static [u8],
}
struct Bindings(Cell<Option<&'static Binding>>);
// SAFETY: only `Gate::bindings` gives it out, and one thread has the gate.
unsafe impl Sync for Bindings {}
static HEAD: Bindings = Bindings(Cell::new(None));
// Match the pinned lazy archive fallback: the separately owned strong
// textdomain body overrides this only when that member is also linked.
unsafe extern "C" {
    fn __gettextdomain() -> *mut c_char;
}
#[cfg(target_arch = "x86_64")]
core::arch::global_asm!(
    ".pushsection .text.__gettextdomain,\"ax\"",
    ".weak __gettextdomain",
    ".hidden __gettextdomain",
    ".type __gettextdomain,@function",
    "__gettextdomain:",
    "lea rax,[rip+.Lvelc_default_gettext_domain]",
    "ret",
    ".size __gettextdomain,.-__gettextdomain",
    ".popsection",
    ".pushsection .rodata",
    ".Lvelc_default_gettext_domain:",
    ".asciz \"messages\"",
    ".popsection",
);
#[cfg(target_arch = "aarch64")]
core::arch::global_asm!(
    ".pushsection .text.__gettextdomain,\"ax\"",
    ".weak __gettextdomain",
    ".hidden __gettextdomain",
    ".type __gettextdomain,%function",
    "__gettextdomain:",
    "adrp x0,.Lvelc_default_gettext_domain",
    "add x0,x0,:lo12:.Lvelc_default_gettext_domain",
    "ret",
    ".size __gettextdomain,.-__gettextdomain",
    ".popsection",
    ".pushsection .rodata",
    ".Lvelc_default_gettext_domain:",
    ".asciz \"messages\"",
    ".popsection",
);
/// # Safety
/// `p` is a string that nobody changes during `'a`.
unsafe fn get<'a>(p: *const c_char) -> &'a CStr {
    // SAFETY: the contract.
    unsafe { CStr::from_ptr(p) }
}
fn saved(s: &[u8]) -> Option<&'static [u8]> {
    let b = block(s.len())?;
    b.copy_from_slice(s);
    Some(b)
}
/// A value that stays.
fn placed<T>(value: T) -> Option<&'static T> {
    // SAFETY: a new block of this size, aligned for every type, gets a value.
    unsafe {
        let p = malloc(size_of::<T>()).cast::<T>();
        if p.is_null() {
            return None;
        }
        p.write(value);
        Some(&*p)
    }
}
fn binding(gate: &Gate, mut found: impl FnMut(&Binding) -> bool) -> Option<&'static Binding> {
    let mut p = gate.bindings().get();
    while let Some(o) = p {
        if found(o) {
            break;
        }
        p = o.prev;
    }
    p
}
/// The binding that is in use for a domain.
fn selected(gate: &Gate, k: &CStr) -> Option<&'static Binding> {
    binding(gate, |o| {
        o.active.get() && o.name == k.to_bytes_with_nul()
    })
}
fn activate(gate: &Gate, selected: &'static Binding) {
    binding(gate, |o| {
        if o.name == selected.name {
            o.active.set(core::ptr::eq(o, selected));
        }
        false
    });
}
#[unsafe(no_mangle)]
unsafe extern "C" fn bindtextdomain(k: *const c_char, d: *const c_char) -> *mut c_char {
    if k.is_null() {
        return null_mut();
    }
    // SAFETY: the C contract.
    let k = unsafe { get(k) };
    let gate = Gate::lock();
    let p = selected(&gate, k);
    let r = if d.is_null() {
        p
    } else {
        // SAFETY: the C contract.
        let d = unsafe { get(d) };
        if k.to_bytes().len() > 255 || d.to_bytes().len() >= 4096 {
            e(22);
            return null_mut();
        }
        if p.is_some_and(|o| o.dir == d.to_bytes_with_nul()) {
            p
        } else {
            select(&gate, k.to_bytes_with_nul(), d.to_bytes_with_nul())
        }
    };
    r.map_or(null_mut(), |o| o.dir.as_ptr().cast_mut().cast())
}
/// Selects a binding again, with the catalogues that it has, or a new one.
fn select(gate: &Gate, k: &[u8], d: &[u8]) -> Option<&'static Binding> {
    let p = if let Some(o) = binding(gate, |o| o.name == k && o.dir == d) {
        o
    } else {
        let name = saved(k)?;
        let Some(dir) = saved(d) else {
            discard(name);
            return None;
        };
        let Some(o) = placed(Binding {
            prev: gate.bindings().get(),
            name,
            dir,
            catalogs: Cell::new(None),
            active: Cell::new(true),
        }) else {
            discard(name);
            discard(dir);
            return None;
        };
        gate.bindings().set(Some(o));
        o
    };
    activate(gate, p);
    Some(p)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn bind_textdomain_codeset(_k: *const c_char, c: *const c_char) -> *mut c_char {
    if !c.is_null() && !unsafe { get(c) }.to_bytes().eq_ignore_ascii_case(b"UTF-8") {
        e(22);
        return null_mut();
    }
    c"UTF-8".as_ptr().cast_mut()
}
verus! {
fn delivery_category(cat:i32)->(r:bool) ensures r==(0<=cat<=5) {(0..=5).contains(&cat)}
/// The next, less specific locale name to try: first without the modifier,
/// then without the territory, then without both.
fn fallback_name(language:usize,name:usize,modifier:bool,has_modifier:bool)->(r:Option<(usize,bool)>)
    requires language<=name
    ensures r==if modifier&&has_modifier {Some((name,false))}
        else if language<name {Some((language,true))} else {None}
{
    if modifier&&has_modifier {Some((name,false))}
    else if language<name {Some((language,true))} else {None}
}
fn singular(n:u64)->(r:bool) ensures r==(n==1) {n==1}
fn index_ok(which:u64,total:u64)->(r:bool)
    ensures r==(which<total),
{which<total}
fn picked(fallback:bool,left:u64,right:u64)->(r:u64)
    ensures r==if fallback {left}else{right},
{if fallback{left}else{right}}
#[allow(clippy::manual_checked_ops)]
fn binary(op:u8,a:u64,b:u64)->(r:Option<u64>)
    ensures r==match op {
      1=>Some((a!=0||b!=0) as u64),2=>Some((a!=0&&b!=0) as u64),3=>Some((a==b) as u64),
      4=>Some((a!=b) as u64),5=>Some((a<b) as u64),6=>Some((a<=b) as u64),
      7=>Some((a>b) as u64),8=>Some((a>=b) as u64),9=>Some(a.wrapping_add(b)),
      10=>Some(a.wrapping_sub(b)),11=>Some(a.wrapping_mul(b)),
      12=>if b!=0{Some(a%b)}else{None},13=>if b!=0{Some(a/b)}else{None},_=>None,
    },
{
    match op{
      1=>Some((a!=0||b!=0) as u64),2=>Some((a!=0&&b!=0) as u64),3=>Some((a==b) as u64),
      4=>Some((a!=b) as u64),5=>Some((a<b) as u64),6=>Some((a<=b) as u64),
      7=>Some((a>b) as u64),8=>Some((a>=b) as u64),9=>Some(a.wrapping_add(b)),
      10=>Some(a.wrapping_sub(b)),11=>Some(a.wrapping_mul(b)),
      12=>if b!=0{Some(a%b)}else{None},13=>if b!=0{Some(a/b)}else{None},_=>None,
    }
}
}
unsafe extern "C" {
    fn __velc_mo_valid(data: *const u8, size: usize) -> bool;
    fn __velc_mo_translation(
        data: *const u8,
        size: usize,
        key: *const u8,
        key_size: usize,
        out: *mut usize,
    ) -> *const u8;
}
verus! {
/// `t` is the part of `data` from `from` on, and a zero is behind it.
spec fn inside(data:Seq<u8>,t:Seq<u8>,from:int)->bool {
    0<=from && from+t.len()<data.len() && t==data.subrange(from,from+t.len()) && data[from+t.len()]==0
}
/// The text for a key, without the zero behind it. The unit `mo` finds it.
#[verifier::external_body]
#[inline(always)]
fn translation<'a>(data:&'a [u8],key:&[u8])->(r:Option<&'a [u8]>)
    ensures match r {Some(x)=>exists|from:int|inside(data@,x@,from),None=>true},
{
    let mut size=0;
    // SAFETY: both slices are live, and the result is a part of `data`.
    unsafe {
        let p=__velc_mo_translation(data.as_ptr(),data.len(),key.as_ptr(),key.len(),&mut size);
        if p.is_null() {None} else {Some(slice::from_raw_parts(p,size))}
    }
}
/// The bytes are a message file.
#[verifier::external_body]
#[inline(always)]
fn valid(data:&[u8])->bool {
    // SAFETY: the slice is live.
    unsafe {__velc_mo_valid(data.as_ptr(),data.len())}
}
/// A new block that stays until `discard`.
#[verifier::external_body]
#[inline(always)]
fn block(n:usize)->(r:Option<&'static mut [u8]>)
    requires n>0,
    ensures r.is_some() ==> r.unwrap().len()==n,
{
    // SAFETY: a new block of this size, which nobody else knows.
    unsafe {
        let p=malloc(n).cast::<u8>();
        if p.is_null() {None} else {Some(filled(p,n))}
    }
}
/// Gives back a block that came from `block`.
#[verifier::external_body]
#[inline(always)]
fn discard(b:&'static [u8]) {
    // SAFETY: the start of the block; the only reference ends here.
    unsafe {free(b.as_ptr().cast_mut().cast())}
}

#[inline(always)]
fn position(s:&[u8],byte:u8)->(r:usize)
    ensures r<=s.len(),r<s.len() ==> s[r as int]==byte,
        forall|j:int|0<=j<r ==> #[trigger] s[j]!=byte,
{
    let mut i=0;
    while i<s.len()
        invariant i<=s.len(),forall|j:int|0<=j<i ==> #[trigger] s[j]!=byte,
        decreases s.len()-i
    {
        if *at(s,i)==byte {return i;}
        i+=1;
    }
    i
}

/// Reads the file whose path is the parts together.
fn open_catalog(parts:&[&[u8]])->Option<&'static [u8]> {
    let mut path=[0u8;4400];
    let mut used=0;
    let mut i=0;
    while i<parts.len()
        invariant used<4400,i<=parts.len(),
        decreases parts.len()-i
    {
        let part=*at(parts,i);
        if part.len()>=4400-used {return None;}
        Room::over(tail_mut(&mut path,used)).copy(part);
        used+=part.len();
        i+=1;
    }
    *at_mut(&mut path,used)=0;
    let Some(fd)=open_file(&ended(&path,Ghost(used as int))) else {return None;};
    let r=read_file(fd);
    close_file(fd);
    r
}
fn read_file(fd:i32)->Option<&'static [u8]> {
    let Some((mode,len))=status(fd) else {return None;};
    if mode&0xf000!=0x8000 || len<28 || len>0x100_0000 {return None;}
    let Some(b)=block(len as usize) else {return None;};
    let full=read_into(fd,b);
    let b:&'static [u8]=b;
    if !full || !valid(b) {
        discard(b);
        return None;
    }
    Some(b)
}
/// DIR/LANGUAGE[_TERRITORY][@MODIFIER]/CATEGORY/DOMAIN.mo without a charset.
fn load(dir:&[u8],domain:&[u8],locale:&[u8],category:&[u8])->Option<&'static [u8]> {
    if position(domain,b'/')<domain.len() || domain.len()==1 && domain[0]==b'.'
        || domain.len()==2 && domain[0]==b'.' && domain[1]==b'.' {
        return None;
    }
    let mark=position(locale,b'@');
    let modifier=tail(locale,mark);
    let name=head(locale,mark);
    let mut name=head(name,position(name,b'.'));
    let mut with=true;
    loop
        decreases name.len(),if with {1int} else {0},
    {
        let ending:&[u8]=if with {modifier} else {&[]};
        let file=open_catalog(&[dir,b"/",name,ending,b"/",category,b"/",domain,b".mo"]);
        if file.is_some() {return file;}
        let language=position(name,b'_');
        let Some((length,next))=fallback_name(language,name.len(),with,modifier.len()!=0) else {return None;};
        name=head(name,length);
        with=next;
    }
}
}
/// The catalogue of a binding for one locale name, loaded at first use. A
/// missing file is looked for again by the next call.
///
/// # Safety
/// `locale` is a string that stays.
unsafe fn catalog(
    o: &'static Binding,
    locale: *const c_char,
    category: usize,
) -> Option<&'static [u8]> {
    let mut p = o.catalogs.get();
    while let Some(c) = p {
        if core::ptr::eq(c.locale, locale) && c.category == category {
            return Some(c.mo);
        }
        p = c.next;
    }
    let mo = load(
        o.dir.split_last()?.1,
        o.name.split_last()?.1,
        // SAFETY: the contract.
        unsafe { get(locale) }.to_bytes(),
        CATEGORIES.get(category)?,
    )?;
    let c = placed(Catalog {
        next: o.catalogs.get(),
        locale,
        category,
        mo,
    });
    if c.is_some() {
        o.catalogs.set(c);
        Some(mo)
    } else {
        discard(mo);
        None
    }
}
verus! {
/// The text of a plural rule that is left, the number, and how many operands it
/// may still have.
struct Expr<'a> {s:&'a [u8],n:u64,budget:u16}

#[inline(always)]
fn prefix(s:&[u8],p:&[u8])->(r:bool)
    ensures r ==> p.len()<=s.len(),
{
    if s.len()<p.len() {return false;}
    let mut i=0;
    while i<p.len()
        invariant i<=p.len()<=s.len(),
        decreases p.len()-i
    {
        if *at(s,i)!=*at(p,i) {return false;}
        i+=1;
    }
    true
}
fn trim(s:&[u8])->(r:&[u8])
    ensures r.len()<=s.len(),
{
    let mut i=0;
    while i<s.len()
        invariant i<=s.len(),
        decreases s.len()-i
    {
        match *at(s,i) {
            b' '|9|10|12|13=>{}
            _=>break,
        }
        i+=1;
    }
    tail(s,i)
}
/// The length, the number and the precedence of the operator at the start.
fn operator(s:&[u8])->(r:Option<(usize,u8,u8)>)
    ensures r.is_some() ==> 1<=r.unwrap().0<=s.len() && 1<=r.unwrap().1<=13 && 1<=r.unwrap().2<=6,
{
    if s.len()==0 {return None;}
    let second=if s.len()>1 {*at(s,1)} else {0};
    match (*at(s,0),second) {
        (b'|',b'|')=>Some((2,1,1)),
        (b'&',b'&')=>Some((2,2,2)),
        (b'=',b'=')=>Some((2,3,3)),
        (b'!',b'=')=>Some((2,4,3)),
        (b'<',b'=')=>Some((2,6,4)),
        (b'>',b'=')=>Some((2,8,4)),
        (b'<',_)=>Some((1,5,4)),
        (b'>',_)=>Some((1,7,4)),
        (b'+',_)=>Some((1,9,5)),
        (b'-',_)=>Some((1,10,5)),
        (b'*',_)=>Some((1,11,6)),
        (b'%',_)=>Some((1,12,6)),
        (b'/',_)=>Some((1,13,6)),
        _=>None,
    }
}
impl<'a> Expr<'a> {
    fn take(&mut self,b:u8)->bool
        ensures final(self).s.len()<=old(self).s.len(),
    {
        self.s=trim(self.s);
        if self.s.len()>0 && *at(self.s,0)==b {
            self.s=tail(self.s,1);
            true
        } else {
            false
        }
    }
    fn decimal(&mut self)->Option<u64>
        ensures final(self).s.len()<=old(self).s.len(),
    {
        let s=trim(self.s);
        let mut v=0u64;
        let mut i=0;
        while i<s.len() && b'0'<=*at(s,i) && *at(s,i)<=b'9'
            invariant i<=s.len(),
            decreases s.len()-i
        {
            let digit=(*at(s,i)-b'0') as u64;
            if v>(u64::MAX-digit)/10 {return None;}
            v=v*10+digit;
            i+=1;
        }
        self.s=tail(s,i);
        if i==0 {None} else {Some(v)}
    }
    fn expr(&mut self,min:u8,depth:u8,eval:bool)->Option<u64>
        ensures final(self).s.len()<=old(self).s.len(),
        decreases depth
    {
        if depth==0 || self.budget==0 {return None;}
        self.budget-=1;
        let d=depth-1;
        let mut a=if self.take(b'!') {
            match self.expr(7,d,eval) {
                Some(x)=>if x==0 {1} else {0},
                None=>return None,
            }
        } else if self.take(b'(') {
            let x=self.expr(0,d,eval);
            if x.is_none() || !self.take(b')') {return None;}
            x.unwrap()
        } else if self.take(b'n') {
            self.n
        } else {
            match self.decimal() {
                Some(x)=>x,
                None=>return None,
            }
        };
        loop
            invariant_except_break self.s.len()<=old(self).s.len(),d<depth,
            ensures self.s.len()<=old(self).s.len(),
            decreases self.s.len()
        {
            self.s=trim(self.s);
            let Some((length,op,p))=operator(self.s) else {break;};
            if p<min {break;}
            self.s=tail(self.s,length);
            let apply=eval && !(op==1 && a!=0 || op==2 && a==0);
            let Some(right)=self.expr(p+1,d,apply) else {return None;};
            if apply {
                match binary(op,a,right) {
                    Some(x)=>a=x,
                    None=>return None,
                }
            } else if eval {
                a=if op==1 {1} else {0};
            }
        }
        if min==0 && self.take(b'?') {
            let Some(yes)=self.expr(0,d,eval && a!=0) else {return None;};
            if !self.take(b':') {return None;}
            let Some(no)=self.expr(0,d,eval && a==0) else {return None;};
            a=picked(a!=0,yes,no);
        }
        Some(a)
    }
}
/// What follows `Plural-Forms:` in its line of the entry for the empty key.
fn plural_forms(m:&[u8])->Option<&[u8]> {
    let Some(meta)=translation(m,b"") else {return None;};
    let mut rest=meta;
    loop
        decreases rest.len()
    {
        let mut end=0;
        while end<rest.len() && *at(rest,end)!=b'\n' && *at(rest,end)!=0
            invariant end<=rest.len(),
            decreases rest.len()-end
        {
            end+=1;
        }
        let line=head(rest,end);
        if prefix(line,b"Plural-Forms:") {return Some(tail(line,13));}
        if end==rest.len() {return None;}
        rest=tail(rest,end+1);
    }
}
/// Which of the forms the rule of the file wants for `n`.
fn rule(m:&[u8],n:u64)->Option<u64> {
    let Some(line)=plural_forms(m) else {return Some(if n!=1 {1} else {0});};
    let i=position(line,b';');
    if i==line.len() {return None;}
    let counts=trim(head(line,i));
    let rest=trim(tail(line,i+1));
    if !prefix(counts,b"nplurals=") {return None;}
    let mut counter=Expr {s:tail(counts,9),n,budget:0};
    let Some(count)=counter.decimal() else {return None;};
    if count==0 {return Some(0);}
    if !prefix(rest,b"plural=") {return None;}
    let mut parser=Expr {s:tail(rest,7),n,budget:512};
    let Some(which)=parser.expr(0,32,true) else {return None;};
    if !parser.take(b';') || !index_ok(which,count) {return None;}
    Some(which)
}
}
verus! {
/// The place of string `which` in strings that a zero parts. The last one need
/// not have a zero in `t`.
fn choice(t:&[u8],which:u64)->(r:Option<usize>)
    ensures r.is_some() ==> r.unwrap()<t.len(),
{
    let mut from=0;
    let mut left=which;
    while from<t.len()
        invariant from<=t.len(),
        decreases left
    {
        if left==0 {return Some(from);}
        from+=position(tail(t,from),0);
        if from<t.len() {from+=1;}
        left-=1;
    }
    None
}
/// A translation in the file. It is a string that ends in the file.
fn lookup<'a>(m:&'a [u8],key:&[u8],plural:bool,n:u64)->(r:Option<&'a [u8]>)
    ensures match r {Some(x)=>exists|from:int|inside(m@,x@,from),None=>true},
{
    let Some(t)=translation(m,key) else {return None;};
    if !plural {return Some(t);}
    let Some(which)=rule(m,n) else {return None;};
    let Some(first)=choice(t,which) else {return None;};
    let text=tail(t,first);
    let r=Some(text);
    assert(inside(m@,r.unwrap()@,(choose|k:int|inside(m@,t@,k))+first)) by {
        let from=choose|from:int|inside(m@,t@,from);
        assert(text@=~=m@.subrange(from+first,from+first+text@.len()));
    }
    r
}
}
fn translate(
    k: *const c_char,
    a: *const c_char,
    b: *const c_char,
    n: u64,
    cat: i32,
) -> *mut c_char {
    let fallback = if singular(n) { a } else { b }.cast_mut();
    if a.is_null() || !delivery_category(cat) {
        return fallback;
    }
    let locale = unsafe { __velc_locale_name(cat) };
    if locale.is_null() {
        return fallback;
    }
    let prior = err();
    let gate = Gate::lock();
    // SAFETY: the C contract; the name of a locale stays.
    let got = unsafe {
        let d = get(if k.is_null() { __gettextdomain() } else { k });
        selected(&gate, d)
            .and_then(|o| catalog(o, locale, cat as usize))
            .and_then(|m| lookup(m, get(a).to_bytes(), !b.is_null(), n))
    }
    .map(|t| t.as_ptr().cast_mut().cast());
    e(prior);
    got.unwrap_or(fallback)
}
#[unsafe(no_mangle)]
extern "C" fn dcngettext(
    k: *const c_char,
    a: *const c_char,
    b: *const c_char,
    n: u64,
    cat: i32,
) -> *mut c_char {
    translate(k, a, b, n, cat)
}
#[unsafe(no_mangle)]
extern "C" fn dngettext(
    k: *const c_char,
    a: *const c_char,
    b: *const c_char,
    n: u64,
) -> *mut c_char {
    translate(k, a, b, n, 5)
}
#[unsafe(no_mangle)]
extern "C" fn dcgettext(k: *const c_char, a: *const c_char, cat: i32) -> *mut c_char {
    translate(k, a, null(), 1, cat)
}
#[unsafe(no_mangle)]
extern "C" fn dgettext(k: *const c_char, a: *const c_char) -> *mut c_char {
    translate(k, a, null(), 1, 5)
}

#[path = "../../velc-lock/src/lib.rs"]
mod sleeping;
use sleeping::Lock;
