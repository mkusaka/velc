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
    // Its own memory, as in musl: a malloc of the program may call this unit.
    #[link_name = "__velc_malloc"]
    fn malloc(n: usize) -> *mut c_void;
    #[link_name = "__velc_free"]
    fn free(p: *mut c_void);
    /// Null in the C locale. Equal names share one permanent pointer.
    fn __velc_locale_name(category: i32) -> *const c_char;
}
core::arch::global_asm!(".hidden __velc_malloc, __velc_free");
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
    name: Block,
    dir: Block,
    catalogs: Cell<Option<&'static Catalog>>,
    active: Cell<bool>,
}
/// One loaded message file. Locale names are compared by their pointer.
struct Catalog {
    next: Option<&'static Catalog>,
    locale: *const c_char,
    category: usize,
    mo: Block,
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
fn saved(s: &[u8]) -> Option<Block> {
    let mut b = block(s.len())?;
    b.bytes_mut().copy_from_slice(s);
    Some(b)
}
/// A value that stays, or the value again without memory for it.
#[inline(always)]
fn placed<T>(value: T) -> Result<&'static T, T> {
    // SAFETY: a new block of this size, aligned for every type, gets a value.
    unsafe {
        let p = malloc(size_of::<T>()).cast::<T>();
        if p.is_null() {
            return Err(value);
        }
        p.write(value);
        Ok(&*p)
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
        o.active.get() && o.name.bytes() == k.to_bytes_with_nul()
    })
}
fn activate(gate: &Gate, selected: &'static Binding) {
    binding(gate, |o| {
        if o.name.bytes() == selected.name.bytes() {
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
        if p.is_some_and(|o| o.dir.bytes() == d.to_bytes_with_nul()) {
            p
        } else {
            select(&gate, k.to_bytes_with_nul(), d.to_bytes_with_nul())
        }
    };
    r.map_or(null_mut(), |o| o.dir.bytes().as_ptr().cast_mut().cast())
}
/// Selects a binding again, with the catalogues that it has, or a new one.
fn select(gate: &Gate, k: &[u8], d: &[u8]) -> Option<&'static Binding> {
    let p = if let Some(o) = binding(gate, |o| o.name.bytes() == k && o.dir.bytes() == d) {
        o
    } else {
        let name = saved(k)?;
        let Some(dir) = saved(d) else {
            discard(name);
            return None;
        };
        match placed(Binding {
            prev: gate.bindings().get(),
            name,
            dir,
            catalogs: Cell::new(None),
            active: Cell::new(true),
        }) {
            Ok(o) => {
                gate.bindings().set(Some(o));
                o
            }
            Err(Binding { name, dir, .. }) => {
                discard(name);
                discard(dir);
                return None;
            }
        }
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
/// A count of forms is a C int, which compares as an unsigned number. As in the
/// reference one form more is allowed; it is there only if the file has it.
fn index_ok(which:u64,total:i32)->(r:bool)
    ensures r==(which<=total as u64),
{which<=total as u64}
}
unsafe extern "C" {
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
/// The text for a key, without the zero behind it. The unit `mo` finds it: it
/// looks for the zero before it gives out a text.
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
/// A block of `malloc`, and the only right to it. It has no copy, and verified
/// code cannot make one from other memory.
#[verifier::external_body]
struct Block(&'static mut [u8]);

impl Block {
    uninterp spec fn size(self)->nat;

    #[verifier::external_body]
    #[inline(always)]
    fn bytes(&self)->(r:&[u8])
        ensures r.len()==self.size(),
    {&*self.0}

    #[verifier::external_body]
    #[inline(always)]
    fn bytes_mut(&mut self)->(r:&mut [u8])
        ensures r.len()==old(self).size(),final(self).size()==old(self).size(),
    {&mut *self.0}
}

/// A new block that stays until `discard`.
#[verifier::external_body]
#[inline(always)]
fn block(n:usize)->(r:Option<Block>)
    requires n>0,
    ensures r.is_some() ==> r.unwrap().size()==n,
{
    // SAFETY: a new block of this size, which nobody else knows.
    unsafe {
        let p=malloc(n).cast::<u8>();
        if p.is_null() {None} else {Some(Block(filled(p,n)))}
    }
}
/// Gives back a block.
#[verifier::external_body]
#[inline(always)]
fn discard(b:Block) {
    // SAFETY: the start of the block; the only right to it ends here.
    unsafe {free(b.0.as_mut_ptr().cast())}
}

#[inline(always)]
pub(super) fn position(s:&[u8],byte:u8)->(r:usize)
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
fn open_catalog(parts:&[&[u8]])->Option<Block> {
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
/// The first file counts even if it is no message file; then nothing is translated.
fn read_file(fd:i32)->Option<Block> {
    let Some((mode,len))=status(fd) else {return None;};
    let len=len as usize;
    if mode&0xf000!=0x8000 || len==0 {return None;}
    let Some(mut b)=block(len) else {return None;};
    if !read_into(fd,b.bytes_mut()) {
        discard(b);
        return None;
    }
    Some(b)
}
/// DIR/LANGUAGE[_TERRITORY][@MODIFIER]/CATEGORY/DOMAIN.mo without a charset.
fn load(dir:&[u8],domain:&[u8],locale:&[u8],category:&[u8])->Option<Block> {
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
            return Some(c.mo.bytes());
        }
        p = c.next;
    }
    let mo = load(
        o.dir.bytes().split_last()?.1,
        o.name.bytes().split_last()?.1,
        // SAFETY: the contract.
        unsafe { get(locale) }.to_bytes(),
        CATEGORIES.get(category)?,
    )?;
    match placed(Catalog {
        next: o.catalogs.get(),
        locale,
        category,
        mo,
    }) {
        Ok(c) => {
            o.catalogs.set(Some(c));
            Some(c.mo.bytes())
        }
        Err(c) => {
            discard(c.mo);
            None
        }
    }
}
verus! {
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
            b' '|9..=13=>{}
            _=>break,
        }
        i+=1;
    }
    tail(s,i)
}
/// The unsigned number at the start as `strtoul` reads it, and what follows. A
/// number that is too large counts as the largest.
fn number(s:&[u8])->(r:(u64,&[u8]))
    ensures r.1.len()<=s.len(),
{
    let text=trim(s);
    let negative=text.len()>0 && *at(text,0)==b'-';
    let from=if negative || text.len()>0 && *at(text,0)==b'+' {1} else {0};
    let mut i=from;
    let mut value=Some(0u64);
    while i<text.len() && b'0'<=*at(text,i) && *at(text,i)<=b'9'
        invariant from<=i<=text.len(),
        decreases text.len()-i
    {
        value=value::decimal_step(value,*at(text,i)-b'0');
        i+=1;
    }
    if i==from {return (0,s);}
    (match value {
        Some(v)=>if negative {0u64.wrapping_sub(v)} else {v},
        None=>u64::MAX,
    },tail(text,i))
}
/// How many forms the header says there are, and its rule. What is missing is
/// two and `n!=1`.
fn plural_forms(header:&[u8])->(i32,&[u8]) {
    let mut count=2;
    let mut rest=header;
    while !prefix(rest,b"Plural-Forms:")
        decreases rest.len()
    {
        let end=position(rest,b'\n');
        if end==rest.len() {return (count,b"n!=1;");}
        rest=tail(rest,end+1);
    }
    rest=trim(tail(rest,13));
    if prefix(rest,b"nplurals=") {
        let (n,after)=number(tail(rest,9));
        count=n as i32;
        rest=after;
    }
    let end=position(rest,b';');
    if end<rest.len() {
        rest=trim(tail(rest,end+1));
        if prefix(rest,b"plural=") {return (count,tail(rest,7));}
    }
    (count,b"n!=1;")
}
/// Which of the forms the rule of the file wants for `n`.
fn rule(m:&[u8],n:u64)->Option<u64> {
    let header=match translation(m,b"") {
        Some(t)=>head(t,position(t,0)),
        None=>head(m,0),
    };
    let (count,rule)=plural_forms(header);
    if count==0 {return Some(0);}
    // An error is the largest number, as in the reference.
    let which=match grammar::evaluate(rule,n) {
        Ok(p)=>p.value,
        Err(_)=>u64::MAX,
    };
    if index_ok(which,count) {Some(which)} else {None}
}
}
verus! {
/// The place of string `which` in strings that a zero parts.
fn choice(t:&[u8],which:u64)->(r:Option<usize>)
    ensures r.is_some() ==> r.unwrap()<=t.len(),
{
    let mut from=0;
    let mut left=which;
    while left>0
        invariant from<=t.len(),
        decreases left
    {
        let length=position(tail(t,from),0);
        if length==t.len()-from {return None;}
        from+=length+1;
        left-=1;
    }
    Some(from)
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

#[path = "../../velc-pleval/src/grammar.rs"]
mod grammar;
#[path = "../../velc-lock/src/lib.rs"]
mod sleeping;
#[path = "../../velc-pleval/src/value.rs"]
mod value;
use sleeping::Lock;
