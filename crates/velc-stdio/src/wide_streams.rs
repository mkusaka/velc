//! Wide characters on streams, in the encoding that the first fwide fixed.
#![allow(clippy::len_zero, clippy::manual_range_contains, clippy::question_mark)]
#[cfg(verus_keep_ghost)]
use super::super::caller::lendable;
use super::super::caller::{Room, at, at_mut, head};
use super::*;
use vstd::prelude::*;
unsafe extern "C" {
    fn __ctype_get_mb_cur_max() -> usize;
    fn __velc_stream_mb_decode(
        dst: *mut i32,
        src: *const u8,
        n: usize,
        state: *mut u32,
        utf: bool,
    ) -> usize;
    fn __velc_stream_mb_encode(dst: *mut u8, wc: i32, utf: bool) -> usize;
}
verus! {
/// Bytes of the character that a decoder found in a window. Zero stands for
/// the null character, and other codes for none.
fn decoder_width(code:usize,window:usize)->(r:Option<usize>)
    ensures r.is_some()==(window>0 && code<=4 && code<=window),
        r.is_some() ==> 1<=r.unwrap()<=window && r.unwrap()==if code==0{1usize}else{code}
{if window==0||code>4||code>window{None}else if code==0{Some(1)}else{Some(code)}}
fn encode_count(n:usize)->(r:bool)
    ensures r==(1<=n<=4)
{1<=n&&n<=4}
fn chunk_room(used:usize,n:usize,cap:usize)->(r:Option<usize>)
    ensures
        r.is_some()==(used as int+n<=cap),
        r.is_some() ==> used<=r.unwrap()<=cap && r.unwrap()==used as int+n,
{
    if used>cap||n>cap-used {None} else {Some(used+n)}
}
fn wide_line_last(n:i32)->(last:usize)
    requires n>0
    ensures last as int+1==n
{(n-1) as usize}

const EILSEQ:i32=84;
const WEOF:u32=u32::MAX;
/// The encoder of the stream.
#[verifier::external_body]
#[inline(always)]
fn encode(to:&mut [u8;4],wc:i32,utf:bool)->usize {
    // SAFETY: no character has more bytes than this array.
    unsafe{__velc_stream_mb_encode(to.as_mut_ptr(),wc,utf)}
}
/// The bytes of a character, if it has any.
fn encoded(wc:i32,utf:bool)->(r:Option<([u8;4],usize)>)
    ensures r matches Some(x) ==> 1<=x.1<=4,
{
    let mut text=[0;4];
    let n=encode(&mut text,wc,utf);
    if encode_count(n) {Some((text,n))} else {None}
}
/// What gets the bytes of a wide string.
pub(super) trait Keep {
    fn keep(&mut self,text:&[u8]);
}
/// Encode as much of a wide string as fits in `room` bytes, like wcsrtombs, and
/// give it to `to`. Tells how much that is, and whether the end was read, which does
/// not happen if the text before it fills the room. None if a character has no
/// encoding.
pub(super) fn encode_piece<K:Keep>(src:&mut Text<'_,i32>,room:usize,utf:bool,to:&mut K)->(r:Option<(usize,bool)>)
    ensures
        final(src).rest().len()<=old(src).rest().len(),
        r matches Some((used,ended)) ==> used<=room && (used>0 ==> final(src).rest().len()<old(src).rest().len()),
{
    let mut used=0;
    loop
        invariant
            used<=room,src.rest().len()<=old(src).rest().len(),
            used>0 ==> src.rest().len()<old(src).rest().len(),
        decreases src.rest().len(),
    {
        if used==room {return Some((used,false));}
        let wc= *src.peek();
        if wc==0 {return Some((used,true));}
        let (text,n)=match encoded(wc,utf) {Some(x)=>x,None=>return None};
        let next=match chunk_room(used,n,room) {Some(next)=>next,None=>return Some((used,false))};
        to.keep(head(&text,n));
        used=next;
        src.skip();
    }
}
/// A part of a wide string for a stream.
struct Piece {
    bytes:[u8;1024],
    used:usize,
}
impl Keep for Piece {
    #[inline(always)]
    fn keep(&mut self,text:&[u8]) {self.add(text);}
}
impl Piece {
    #[inline(always)]
    fn add(&mut self,text:&[u8]) {
        if self.used>=1024 || text.len()>1024-self.used || text.len()==0 {return;}
        // Most characters have one byte, and need no loop.
        *at_mut(&mut self.bytes,self.used) = *at(text,0);
        let mut i=1;
        while i<text.len()
            invariant i<=text.len(),self.used+text.len()<=1024,self.used==old(self).used,
            decreases text.len()-i,
        {
            *at_mut(&mut self.bytes,self.used+i) = *at(text,i);
            i+=1;
        }
        self.used+=text.len();
    }
}
/// Writes all of these bytes, or tells that it failed.
#[inline(always)]
fn write_piece(f:&mut Stream<'_>,text:&[u8])->bool {f.text(text)>=text.len()}
#[verifier::external_body]
#[inline(always)]
fn is_utf(f:&Stream<'_>)->bool {f.file().utf()}
/// Writes a wide string. The result is the length of the last piece, or -1.
fn write_wide(mut f:Stream<'_>,mut s:Text<'_,i32>)->i32 {
    let mut piece=Piece{bytes:[0;1024],used:0};
    loop
        decreases s.rest().len(),
    {
        piece.used=0;
        let (n,ended)=match encode_piece(&mut s,1024,is_utf(&f),&mut piece) {Some(x)=>x,None=>return -1};
        if n==0 {return 0;}
        if !write_piece(&mut f,head(&piece.bytes,n)) {return -1;}
        if ended {return n as i32;}
    }
}
/// The first use as a wide stream fixes the encoding.
#[verifier::external_body]
#[inline(always)]
fn orient(f:&mut Stream<'_>)
    ensures final(f)@==old(f)@,
{f.file().orient(1);}
/// Leaves an error in the stream.
#[verifier::external_body]
#[inline(always)]
fn broken(f:&mut Stream<'_>)
    ensures final(f)@==old(f)@,
{f.file().raise(F_ERR);}
/// The stream is not at its end any more.
#[verifier::external_body]
#[inline(always)]
fn continues(f:&mut Stream<'_>)
    ensures final(f)@==old(f)@,
{f.file().clear(F_EOF);}
/// Tells the program that the bytes are no character.
#[verifier::external_body]
fn illegal() {errno(EILSEQ);}
/// The decoder of the stream, for a character or a part of it. As mbrtowc, it gives the
/// bytes that it took, or 0 for the null character, and other codes for no character yet and
/// for none at all.
#[verifier::external_body]
#[inline(always)]
fn decode(text:&[u8],state:&mut u32,utf:bool)->(r:(usize,i32))
    requires 1<=text@.len()<=4,
{
    let mut wc=0;
    // SAFETY: the bytes of the slice.
    let code=unsafe{__velc_stream_mb_decode(&raw mut wc,text.as_ptr(),text.len(),state,utf)};
    (code,wc)
}
pub(super) enum Decoded {
    Bad,
    More,
    Char(i32),
}
/// One more byte of a character.
pub(super) fn decode_byte(b:u8,state:&mut u32,utf:bool)->Decoded {
    let text=[b];
    let (code,wc)=decode(&text,state,utf);
    if code<=1 {Decoded::Char(wc)} else if code==usize::MAX-1 {Decoded::More} else {Decoded::Bad}
}
/// The next character of the stream, or `WEOF`. The byte that ends a character too early
/// stays in the stream.
fn next(f:&mut Stream<'_>)->u32 {
    orient(f);
    next_oriented(f)
}
#[inline(always)]
#[verifier::exec_allows_no_decreases_clause]
fn next_oriented(f:&mut Stream<'_>)->u32 {
    let utf=is_utf(f);
    let window=f.buffer().peek();
    let n=if window.len()<4 {window.len()} else {4};
    if n!=0 {
        let mut state=0;
        let (code,wc)=decode(head(window,n),&mut state,utf);
        if let Some(width)=decoder_width(code,n) {
            f.buffer().skip(width);
            return wc as u32;
        }
        // An incomplete character counts as invalid here, although its rest may follow.
        illegal();
    }
    let mut state=0;
    let mut first=true;
    loop {
        let (c,_)=f.next();
        if c<0 {
            if !first {
                broken(f);
                illegal();
            }
            return WEOF;
        }
        let byte=[c as u8];
        let (code,wc)=decode(&byte,&mut state,is_utf(f));
        if code<=1 {return wc as u32;}
        if code!=usize::MAX-1 {
            if !first {
                broken(f);
                f.unread(c as u8);
                continues(f);
            }
            return WEOF;
        }
        first=false;
    }
}
/// Widen buffered ASCII without entering the multibyte decoder for each byte.
#[inline(always)]
fn widen_line_ascii(line:&mut Room<'_,i32>,used:usize,last:usize,bytes:&[u8])->(r:(usize,bool))
    requires used<=last<old(line).all().len(),
    ensures r.0<=bytes.len(), used+r.0<=last, final(line).all().len()==old(line).all().len(),
        r.1 == (r.0>0 && bytes@[r.0 as int-1]==10),
        forall|j:int| 0<=j<r.0 ==> #[trigger] final(line).all()[used+j].is_init()
             && final(line).all()[used+j].value()==bytes@[j] as i32 && bytes@[j]<128,
{
    let room=last-used;
    let bound=if bytes.len()<room {bytes.len()} else {room};
    let mut i=0;
    while i<bound
        invariant i<=bound<=bytes.len(),used+bound<=last<line.all().len(),
            line.all().len()==old(line).all().len(),
            forall|j:int| 0<=j<i ==> #[trigger] line.all()[used+j].is_init()
                && line.all()[used+j].value()==bytes@[j] as i32 && bytes@[j]<128,
            forall|j:int| 0<=j<i ==> #[trigger] bytes@[j]!=10,
        decreases bound-i,
    {
        let b=bytes[i];
        if b>=128 {
            proof {
                assert forall|j:int| 0<=j<i implies #[trigger] line.all()[used+j].is_init()
                    && line.all()[used+j].value()==bytes@[j] as i32 && bytes@[j]<128 by {};
            }
            return (i,false);
        }
        let ghost before=line.all();
        line.set(used+i,b as i32);
        proof {
            assert forall|j:int| 0<=j<i+1 implies #[trigger] line.all()[used+j].is_init()
                && line.all()[used+j].value()==bytes@[j] as i32 && bytes@[j]<128 by {
                if j<i {
                    assert(line.all()[used+j]==before[used+j]);
                    assert(before[used+j].is_init()
                        && before[used+j].value()==bytes@[j] as i32 && bytes@[j]<128);
                } else {
                    assert(j==i);
                    assert(line.all()[used+j].is_init() && line.all()[used+j].value()==b as i32);
                    assert(bytes@[j]==b);
                }
            }
        }
        i+=1;
        if b==10 {
            proof {
                assert forall|j:int| 0<=j<i implies #[trigger] line.all()[used+j].is_init()
                    && line.all()[used+j].value()==bytes@[j] as i32 && bytes@[j]<128 by {};
            }
            return (i,true);
        }
    }
    proof {
        assert forall|j:int| 0<=j<i implies #[trigger] line.all()[used+j].is_init()
            && line.all()[used+j].value()==bytes@[j] as i32 && bytes@[j]<128 by {};
    }
    (i,false)
}
/// Reads a line of at most `n-1` characters and puts a zero behind it. Tells how
/// many there are.
///
/// # Safety
/// `dst` is an array of `n` characters, which nobody else uses.
unsafe fn read_wide_line(dst:*mut i32,n:i32,mut f:Stream<'_>)->(r:usize)
    requires n>0,lendable(dst,n as int),
    ensures r<n,
{
    let mut line=unsafe{Room::new(dst,n as usize)};
    let last=wide_line_last(n);
    let mut used=0;
    if last!=0 {orient(&mut f);}
    while used<last
        invariant used<=last,last+1==n,line.all().len()==n,
        decreases last-used,
    {
        let (got,ended)=widen_line_ascii(&mut line,used,last,f.buffer().peek());
        if got!=0 {
            f.buffer().skip(got);
            used+=got;
            if ended || used==last {break;}
        }
        let wc=next_oriented(&mut f);
        if wc==WEOF {break;}
        line.set(used,wc as i32);
        used+=1;
        if wc==10 {break;}
    }
    line.set(used,0);
    used
}
}
impl Keep for Buffer {
    #[inline(always)]
    fn keep(&mut self, text: &[u8]) {
        self.extend(text);
    }
}
impl File {
    pub(super) fn orient(&self, mode: i32) -> i32 {
        if mode != 0 && self.encoding.get() == Encoding::Undecided {
            let utf = unsafe { __ctype_get_mb_cur_max() } > 1;
            self.encoding
                .set(if utf { Encoding::Utf8 } else { Encoding::Bytes });
        }
        self.mode.set(choose_orientation(self.mode.get(), mode));
        self.mode.get()
    }
    pub(super) fn utf(&self) -> bool {
        self.encoding.get() == Encoding::Utf8
    }
}
/// The next character of a stream, or `WEOF`.
#[inline(always)]
fn get(f: &File) -> u32 {
    // SAFETY: the callers have the lock, or the promise of the C caller.
    next(&mut unsafe { Stream::new(f) })
}
pub(crate) fn put(f: &File, wc: i32) -> u32 {
    f.orient(1);
    let good = if (0..128).contains(&wc) {
        put_byte(f, wc as u8) >= 0
    } else {
        encoded(wc, f.utf()).is_some_and(|(text, n)| output(f, text.as_ptr(), n) >= n)
    };
    if good {
        return wc as u32;
    }
    f.raise(F_ERR);
    WEOF
}
/// Formatted wide output, which reports only its own errors.
pub(crate) fn formatted_wide(f: &File, run: impl FnOnce() -> i32) -> i32 {
    f.orient(1);
    let earlier = f.flags.get() & F_ERR;
    f.clear(F_ERR);
    let r = run();
    let r = if f.failed() { -1 } else { r };
    f.raise(earlier);
    r
}
/// # Safety
/// A live FILE.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fwide(p: *const c_void, mode: i32) -> i32 {
    let (f, _guard) = unsafe { locked(p) };
    f.orient(mode)
}
/// # Safety
/// A live FILE that no other thread uses.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __fgetwc_unlocked(p: *const c_void) -> u32 {
    get(unsafe { file(p) })
}
/// # Safety
/// A live FILE that no other thread uses.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __fputwc_unlocked(wc: i32, p: *const c_void) -> u32 {
    put(unsafe { file(p) }, wc)
}
/// # Safety
/// A live FILE.
// Not inlined, or LLVM would give it and the function that only calls it one
// address.
#[inline(never)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fgetwc(p: *const c_void) -> u32 {
    let (f, _guard) = unsafe { locked(p) };
    get(f)
}
/// # Safety
/// A live FILE.
// Not inlined, or LLVM would give it and the function that only calls it one
// address.
#[inline(never)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fputwc(wc: i32, p: *const c_void) -> u32 {
    let (f, _guard) = unsafe { locked(p) };
    put(f, wc)
}
/// # Safety
/// A live FILE.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getwc(p: *const c_void) -> u32 {
    unsafe { fgetwc(p) }
}
/// # Safety
/// A live FILE.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn putwc(wc: i32, p: *const c_void) -> u32 {
    unsafe { fputwc(wc, p) }
}
#[unsafe(no_mangle)]
pub extern "C" fn getwchar() -> u32 {
    unsafe { fgetwc(ptr::from_ref(&INPUT).cast()) }
}
#[unsafe(no_mangle)]
pub extern "C" fn putwchar(wc: i32) -> u32 {
    unsafe { fputwc(wc, ptr::from_ref(&OUTPUT).cast()) }
}
/// # Safety
/// A live FILE.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ungetwc(wc: u32, p: *const c_void) -> u32 {
    let (f, _guard) = unsafe { locked(p) };
    f.orient(1);
    if !f.reads() {
        to_read(f);
    }
    if !f.reads() || wc == WEOF {
        return WEOF;
    }
    let text = encoded(wc as i32, f.utf());
    let pushed = text
        .as_ref()
        .and_then(|(text, n)| text.get(..*n))
        .is_some_and(|text| push_back(f, text));
    if pushed { wc } else { WEOF }
}
/// # Safety
/// A live FILE and a writable destination of n wide characters.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fgetws(dst: *mut i32, n: i32, p: *const c_void) -> *mut i32 {
    if n == 0 {
        return dst;
    }
    if n < 0 {
        return fail(EINVAL, ptr::null_mut());
    }
    let (f, _guard) = unsafe { locked(p) };
    // SAFETY: the array of the C caller.
    let used = unsafe { read_wide_line(dst, n, Stream::new(f)) };
    if used == 0 || f.failed() {
        ptr::null_mut()
    } else {
        dst
    }
}
/// The result is the length of the last piece that was written.
///
/// # Safety
/// A live FILE and a terminated wide string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fputws(s: *const i32, p: *const c_void) -> i32 {
    let (f, _guard) = unsafe { locked(p) };
    f.orient(1);
    // SAFETY: the string of the C caller.
    unsafe { write_wide(Stream::new(f), Text::wide(s)) }
}
core::arch::global_asm!(
    ".weak fgetwc_unlocked,getwc_unlocked,fputwc_unlocked,putwc_unlocked",
    ".set fgetwc_unlocked,__fgetwc_unlocked",
    ".set getwc_unlocked,__fgetwc_unlocked",
    ".set fputwc_unlocked,__fputwc_unlocked",
    ".set putwc_unlocked,__fputwc_unlocked",
    ".weak getwchar_unlocked,putwchar_unlocked,fgetws_unlocked,fputws_unlocked",
    ".set getwchar_unlocked,getwchar",
    ".set putwchar_unlocked,putwchar",
    ".set fgetws_unlocked,fgetws",
    ".set fputws_unlocked,fputws",
);
