//! Verified arithmetic and decision logic called by the static startup object.
#[cfg(verus_keep_ghost)]
use vstd::arithmetic::div_mod::*;
use vstd::prelude::*;

verus! {

pub const PHDR_BYTES: usize = 56;
pub const PHDR_ALIGN: usize = 8;
pub const MIN_TP_ALIGN: usize = 16;
pub const TCB_BYTES: usize = 2640;
pub const CANARY_OFFSET: usize = 40;
pub const ERRNO_OFFSET: usize = 52;
pub const ERR_LIMIT: usize = 4095;
pub const ERR_START: usize = usize::MAX - ERR_LIMIT + 1;

#[inline(always)]
pub(super) fn errno_from_raw(raw: usize) -> (r: i32)
    ensures
        if raw >= ERR_START {
            1 <= r <= ERR_LIMIT && r as int == usize::MAX as int + 1 - raw as int
        } else { r == 0 }
{
    if raw >= ERR_START {
        (usize::MAX - raw + 1) as i32
    } else {
        0
    }
}

pub(super) fn context_reuse(early:usize,stack:usize,stored:usize,bias:usize,loaded:bool)->(r:Option<bool>)
    ensures r==if early==0 {Some(false)} else if loaded && early==stack && stored==bias {Some(true)} else {None}
{if early==0 {Some(false)} else if loaded && early==stack && stored==bias {Some(true)} else {None}}

// The address of the executable's live variant-II initial image is recorded in
// DTV[1]. Only the initialized bytes may change after eager relocation; no
// writes extend into TLS BSS, TCB, DTV, canary or a DSO TLS image.
#[cfg(target_arch = "x86_64")]
pub(super) fn refresh_window(source:usize, image:usize, tp:usize, offset:usize, initialized:usize, bytes:usize)->(r:bool)
    ensures r == (source>0 && image>0 && initialized<=bytes && bytes<=offset &&
        image as int+offset==tp && source as int+initialized<=usize::MAX &&
        (source as int+initialized<=image || image as int+initialized<=source)),
        r ==> image as int+initialized<=tp && image as int+bytes<=tp
{
    if source==0 || image==0 || initialized>bytes || bytes>offset || image>tp ||
       tp-image!=offset || initialized>usize::MAX-source {return false;}
    source+initialized<=image || image+initialized<=source
}

pub(super) fn argc_offset(argc: usize) -> (r: Option<usize>)
    ensures
        match r {
            Some(n) => argc <= i32::MAX as usize && n as int == argc as int + 1
                && n as int * 8 <= isize::MAX as int,
            None => argc > i32::MAX as usize || argc >= isize::MAX as usize / 8,
        }
{
    if argc <= i32::MAX as usize && argc < isize::MAX as usize / 8 {
        Some(argc + 1)
    } else {
        None
    }
}

// The musl CRT supplies argc and argv directly. A validated offset is
// relative to argv; there is no synthetic stack pointer or preceding load.
pub(super) fn legacy_argv_offset(argc:i32, argv:usize)->(r:Option<usize>)
    ensures match r {
        Some(n) => argc>=0 && argv!=0 && argv%8==0 &&
                   n as int==argc as int+1 && argv as int+8*n as int <= usize::MAX,
        None => argc<0 || argv==0 || argv%8!=0 ||
                argv as int+8*(argc as int+1)>usize::MAX,
    }
{
    if argc<0 || argv==0 || !argv.is_multiple_of(8) {return None;}
    let n=argc as usize+1;
    if n>(usize::MAX-argv)/8 {None} else {Some(n)}
}

pub enum AuxField {
    Other,
    Phdr,
    Phent,
    Phnum,
    Uid,
    Euid,
    Gid,
    Egid,
    Secure,
    Random,
}

pub(super) fn aux_field(tag: usize) -> (r: AuxField)
    ensures
        matches!(r, AuxField::Phdr) <==> tag == 3,
        matches!(r, AuxField::Phent) <==> tag == 4,
        matches!(r, AuxField::Phnum) <==> tag == 5,
        matches!(r, AuxField::Uid) <==> tag == 11,
        matches!(r, AuxField::Euid) <==> tag == 12,
        matches!(r, AuxField::Gid) <==> tag == 13,
        matches!(r, AuxField::Egid) <==> tag == 14,
        matches!(r, AuxField::Secure) <==> tag == 23,
        matches!(r, AuxField::Random) <==> tag == 25,
{
    match tag {
        3 => AuxField::Phdr,
        4 => AuxField::Phent,
        5 => AuxField::Phnum,
        11 => AuxField::Uid,
        12 => AuxField::Euid,
        13 => AuxField::Gid,
        14 => AuxField::Egid,
        23 => AuxField::Secure,
        25 => AuxField::Random,
        _ => AuxField::Other,
    }
}

pub struct StartupAux {
    pub phdr: usize,
    pub phent: usize,
    pub phnum: usize,
    pub uid: usize,
    pub euid: usize,
    pub gid: usize,
    pub egid: usize,
    pub secure: bool,
    pub random: usize,
}

pub(super) fn empty_aux() -> (r: StartupAux)
    ensures r.phdr == 0, r.phent == 0, r.phnum == 0, r.uid == 0, r.euid == 0, r.gid == 0, r.egid == 0, !r.secure, r.random == 0,
{
    StartupAux { phdr: 0, phent: 0, phnum: 0, uid: 0, euid: 0, gid: 0, egid: 0, secure: false, random: 0 }
}

pub(super) fn aux_update(mut prev: StartupAux, tag: usize, value: usize) -> (r: StartupAux)
    ensures
        r.phdr == if tag == 3 { value } else { prev.phdr },
        r.phent == if tag == 4 { value } else { prev.phent },
        r.phnum == if tag == 5 { value } else { prev.phnum },
        r.uid == if tag == 11 { value } else { prev.uid },
        r.euid == if tag == 12 { value } else { prev.euid },
        r.gid == if tag == 13 { value } else { prev.gid },
        r.egid == if tag == 14 { value } else { prev.egid },
        r.secure == (prev.secure || (tag == 23 && value != 0)),
        r.random == if tag == 25 { value } else { prev.random },
{
    match aux_field(tag) {
        AuxField::Phdr => prev.phdr = value,
        AuxField::Phent => prev.phent = value,
        AuxField::Phnum => prev.phnum = value,
        AuxField::Uid => prev.uid = value,
        AuxField::Euid => prev.euid = value,
        AuxField::Gid => prev.gid = value,
        AuxField::Egid => prev.egid = value,
        AuxField::Secure => prev.secure = prev.secure || value != 0,
        AuxField::Random => prev.random = value,
        AuxField::Other => {},
    }
    prev
}

#[inline(always)]
pub(super) fn guard_from_entropy(entropy: u64) -> (r: u64)
    ensures
        r & 0xff00 == 0,
        r & !0xff00u64 == entropy & !0xff00u64,
{
    let r = entropy & !0xff00u64;
    assert((entropy & !0xff00u64) & 0xff00u64 == 0) by(bit_vector);
    assert((entropy & !0xff00u64) & !0xff00u64 == entropy & !0xff00u64) by(bit_vector);
    r
}

#[allow(clippy::manual_is_multiple_of)] // Verus models unsigned remainder.
pub(super) fn phdr_shape(addr: usize, count: usize, ent: usize, secure: bool) -> (r: bool)
    ensures r <==> !secure && addr != 0 && addr % PHDR_ALIGN == 0 && 0 < count <= 65535
        && ent == PHDR_BYTES
        && count as int * PHDR_BYTES as int <= isize::MAX as int
        && addr as int + count as int * PHDR_BYTES as int <= usize::MAX as int
{
    if secure || addr == 0 || addr % PHDR_ALIGN != 0
        || count == 0 || count > 65535 || ent != PHDR_BYTES
        || count > (isize::MAX as usize) / PHDR_BYTES
    {
        return false;
    }
    let size = count * PHDR_BYTES;
    addr <= usize::MAX - size
}

pub enum PhdrKind {
    Ignore,
    Reject,
    Tls,
}

pub(super) fn phdr_kind(kind: u32, memsz: usize, pie: bool, loaded: bool) -> (r: PhdrKind)
    ensures
        matches!(r, PhdrKind::Reject) <==> (kind == 2 && !pie) || (kind == 3 && !(pie && loaded)),
        matches!(r, PhdrKind::Tls) <==> kind == 7 && memsz != 0,
{
    match kind {
        2 if !pie => PhdrKind::Reject,
        3 if !pie || !loaded => PhdrKind::Reject,
        7 if memsz != 0 => PhdrKind::Tls,
        _ => PhdrKind::Ignore,
    }
}

pub(super) fn image_address(base:usize, vaddr:usize) -> (r:Option<usize>)
    ensures
        r.is_some() <==> base as int + vaddr <= usize::MAX,
        r.is_some() ==> r.unwrap() as int == base as int + vaddr,
{
    if base>usize::MAX-vaddr { None } else { Some(base+vaddr) }
}

pub struct TlsPlan {
    // Variant I derives its own image offset and only needs the alignment.
    #[cfg_attr(target_arch = "aarch64", allow(dead_code))]
    pub offset: usize,
    pub align: usize,
}

pub open spec fn effective_align(a: usize) -> usize {
    if a == 0 { 1 } else { a }
}

pub open spec fn machine_alignment(a: usize) -> bool {
    a > 0 && (a & (a - 1) as usize) == 0
}

// Congruence without adding the original address and memory size as a
// machine word; both can individually fit even when their sum does not.
fn residue_sum(x: usize, y: usize, a: usize) -> (r: usize)
    requires a > 0
    ensures r < a, r as int == (x as int + y as int) % (a as int),
{
    let xr = x % a;
    let yr = y % a;
    let room = a - yr;
    proof {
        lemma_add_mod_noop(x as int, y as int, a as int);
    }
    if xr < room {
        let r = xr + yr;
        proof { lemma_small_mod(r as nat, a as nat); }
        r
    } else {
        let r = xr - room;
        proof {
            lemma_small_mod(r as nat, a as nat);
            lemma_add_mod_noop(r as int, a as int, a as int);
            lemma_mod_self_0(a as int);
            assert((xr as int + yr as int) % (a as int) == (r as int + a as int) % (a as int));
        }
        r
    }
}

fn residue_padding(r: usize, a: usize) -> (pad: usize)
    requires 0 <= r < a
    ensures pad < a, (r as int + pad as int) % a as int == 0,
        pad == if r == 0 { 0 } else { (a - r) as usize },
{
    if r == 0 {
        proof { lemma_small_mod(0nat, a as nat); }
        0
    } else {
        let pad = a - r;
        proof { lemma_mod_self_0(a as int); }
        pad
    }
}

pub open spec fn tls_padding(addr: usize, size: usize, align: usize) -> int {
    let r = (addr as int + size as int) % align as int;
    if r == 0 { 0int } else { align as int - r }
}

pub(super) fn tls_plan(vaddr: usize, filesz: usize, memsz: usize, declared_align: usize, seen: bool)
    -> (r: Option<TlsPlan>)
    ensures
        match r {
            Some(p) => !seen && vaddr > 0 && 0 < memsz && filesz <= memsz
                && filesz as int + vaddr as int <= usize::MAX as int
                && memsz <= p.offset && (p.offset as int - memsz as int) < effective_align(declared_align)
                && (vaddr as int + p.offset as int) % effective_align(declared_align) as int == 0
                && p.align >= MIN_TP_ALIGN && p.align >= effective_align(declared_align)
                && machine_alignment(effective_align(declared_align)),
            None => seen || vaddr == 0 || memsz == 0 || filesz > memsz
                || filesz as int + vaddr as int > usize::MAX as int
                || !machine_alignment(effective_align(declared_align))
                || memsz as int + tls_padding(vaddr, memsz, effective_align(declared_align)) > usize::MAX as int,
        }
{
    if seen || vaddr == 0 || memsz == 0 || filesz > memsz || vaddr > usize::MAX - filesz {
        return None;
    }
    let a = if declared_align == 0 { 1 } else { declared_align };
    if (a & (a - 1)) != 0 {
        return None;
    }
    let r = residue_sum(vaddr, memsz, a);
    let pad = residue_padding(r, a);
    if memsz > usize::MAX - pad {
        return None;
    }
    let offset = memsz + pad;
    proof {
        lemma_small_mod(pad as nat, a as nat);
        lemma_add_mod_noop(vaddr as int + memsz as int, pad as int, a as int);
    }
    let align = if a < MIN_TP_ALIGN { MIN_TP_ALIGN } else { a };
    Some(TlsPlan { offset, align })
}

pub(super) fn tcb_envelope(offset: usize, align: usize) -> (r: Option<usize>)
    requires align >= MIN_TP_ALIGN,
    ensures
        match r {
            Some(n) => n as int == offset as int + align as int + TCB_BYTES as int
                && n <= isize::MAX as usize,
            None => offset as int + align as int + TCB_BYTES as int > isize::MAX as int,
        }
{
    let max = isize::MAX as usize;
    if align > max - TCB_BYTES { return None; }
    let extra = align + TCB_BYTES;
    if offset > max - extra { return None; }
    Some(offset + extra)
}

#[cfg(target_arch = "x86_64")]
pub struct Placement {
    pub tp: usize,
    pub image: usize,
}

#[cfg(target_arch = "x86_64")]
pub(super) fn tcb_place(
    map: usize, len: usize, offset: usize, align: usize, source: usize, filesz: usize,
) -> (r: Option<Placement>)
    requires
        align >= MIN_TP_ALIGN,
        len as int == offset as int + align as int + TCB_BYTES as int,
    ensures match r {
        Some(p) => map <= p.image && p.image as int + offset as int == p.tp as int
            && p.tp % align == 0 && p.tp as int + TCB_BYTES as int <= map as int + len as int
            && (p.image as int - map as int) < align
            && p.tp % MIN_TP_ALIGN == 0
            && p.tp as int + CANARY_OFFSET as int + 8 <= map as int + len as int
            && p.tp as int + ERRNO_OFFSET as int + 4 <= map as int + len as int
            && p.image as int + filesz as int <= p.tp as int
            && filesz as int + source as int <= usize::MAX as int
            && filesz <= isize::MAX as usize
            && filesz <= offset
            && (filesz == 0 || source != 0)
            && map as int + len as int <= usize::MAX as int,
        None => true,
    }
{
    if map > usize::MAX - len || filesz > offset || filesz > isize::MAX as usize
        || source > usize::MAX - filesz || (filesz != 0 && source == 0)
    {
        return None;
    }
    let unaligned = map + offset;
    let r = unaligned % align;
    let pad = residue_padding(r, align);
    let tp = unaligned + pad;
    proof {
        lemma_small_mod(pad as nat, align as nat);
        lemma_add_mod_noop(unaligned as int, pad as int, align as int);
    }
    #[allow(clippy::manual_is_multiple_of)]
    if tp % MIN_TP_ALIGN != 0 { return None; }
    Some(Placement { tp, image: tp - offset })
}

} // verus!

verus! {
/// A zero errno action preserves the previous TLS errno; a nonzero action
/// reports the exact Linux error and returns -1. Successful high raw values
/// retain their two's-complement signed interpretation.
#[inline(always)]
pub(super) fn wrap_result(raw:usize) -> (r:(isize,i32))
    ensures
        raw >= ERR_START ==> r.0 == -1 && 1<=r.1<=ERR_LIMIT &&
            r.1 as int == usize::MAX as int + 1 - raw,
        raw < ERR_START ==> r.1 == 0 && r.0 as int ==
            (if raw<=isize::MAX { raw as int } else { raw as int-usize::MAX as int-1 })
{
    let error=errno_from_raw(raw);
    if error!=0 { (-1,error) }
    else if raw<=isize::MAX as usize { (raw as isize,0) }
    else { (-1-((usize::MAX-raw) as isize),0) }
}

/// Linux x86-64 returns pid_t in the low word. This has no errno branch.
/// The pid chosen by the kernel remains external.
#[inline(always)]
pub(super) fn pid_word(raw:usize) -> (r:i32)
    ensures
        0<=raw<=i32::MAX ==> r as int == raw,
        r as int == if raw as int % 4294967296 <= 2147483647 {
            raw as int % 4294967296
        } else { (raw as int % 4294967296)-4294967296 }
{
    let low=(raw as u64)%4294967296u64;
    if raw<=i32::MAX as usize {
        proof { vstd::arithmetic::div_mod::lemma_small_mod(raw as nat,4294967296nat); }
    }
    if low<=i32::MAX as u64 { low as i32 } else { -1-((4294967295u64-low) as i32) }
}
}
verus! {
/// This bounded static runtime does not support credential transitions.
/// Do not trust AT_SECURE alone if real and effective identities differ.
#[inline(always)]
pub(super) fn privileged_image(s:&StartupAux)->(r:bool)
    ensures r==(s.secure || s.uid!=s.euid || s.gid!=s.egid)
{
    s.secure || s.uid!=s.euid || s.gid!=s.egid
}

#[inline(always)]
pub(super) fn describe_static(count:usize,tls:usize)->(r:Option<(u16,usize)>)
    ensures
        r.is_none()==(count==0 || count>65535),
        r.is_some() ==> r.unwrap().0 as int==count as int &&
            r.unwrap().1==(if tls==0 {0usize}else{1usize})
{
    if count==0 || count>65535 {None}
    else {Some((count as u16,if tls==0{0}else{1}))}
}
}

verus! {

// The LP64 ABI prefix is 200 bytes. Private fields precede
// independent thread-management slots and 128 (pointer,generation) cells and 34 DTV words.
pub(super) const DTV_OFFSET: usize=2368;
pub(super) const DTV_IMAGE:usize=2376;
pub(super) const TID_OFFSET:usize=48;
pub(super) const CLEARTID_OFFSET:usize=232;
pub(super) const KEYS_OFFSET:usize=320;

#[derive(Copy,Clone)]
pub(super) struct Record {
    pub tp:usize, pub image:usize, pub dtv:usize, pub keys:usize, pub clear:usize
}

#[cfg(target_arch = "x86_64")]
#[allow(clippy::manual_is_multiple_of,clippy::question_mark)]
pub(super) fn new_record(
    map:usize,len:usize,offset:usize,align:usize,source:usize,filesz:usize,
)->(r:Option<Record>)
    ensures r.is_some() ==> {
        let b=r.unwrap();
        &&& map>0 && map<=b.image && b.image as int+offset==b.tp as int
        &&& b.tp%16==0 && b.tp as int+TCB_BYTES<=map as int+len
        &&& b.tp as int+CANARY_OFFSET+8<=b.tp as int+TID_OFFSET
        &&& b.tp as int+TID_OFFSET+4==b.tp as int+ERRNO_OFFSET
        &&& b.tp as int+ERRNO_OFFSET+4<=b.dtv
        &&& b.dtv as int==b.tp as int+DTV_OFFSET && b.dtv%8==0
        &&& b.dtv as int+8==b.tp as int+DTV_IMAGE && b.dtv as int+272<=b.tp as int+TCB_BYTES && b.keys as int+2048<=b.dtv
        &&& b.clear as int==b.tp as int+CLEARTID_OFFSET && b.clear%4==0
        &&& b.keys as int==b.tp as int+KEYS_OFFSET && b.keys%8==0
        &&& b.keys as int+2048<=map as int+len && b.clear as int+4<=b.keys
        &&& map as int+len<=usize::MAX
        &&& b.image as int+filesz<=b.tp && source as int+filesz<=usize::MAX
    }
{
    if map==0 || align<MIN_TP_ALIGN {return None;}
    let Some(total)=tcb_envelope(offset,align) else {return None;};
    if len!=total {return None;}
    let Some(place)=tcb_place(map,len,offset,align,source,filesz) else {return None;};
    let tp=place.tp;
    Some(Record{tp,image:place.image,dtv:tp+DTV_OFFSET,keys:tp+KEYS_OFFSET,clear:tp+CLEARTID_OFFSET})
}

#[inline(always)]
#[allow(clippy::manual_is_multiple_of)]
pub(super) fn robust_words(tp:usize)->(r:Option<(usize,usize,usize)>)
    ensures r.is_some() <==> tp!=0 && tp%8==0 && tp as int+160<=usize::MAX,
            r.is_some() ==> r.unwrap().0 as int==tp as int+136 &&
                r.unwrap().1 as int==tp as int+144 && r.unwrap().2 as int==tp as int+152 &&
                r.unwrap().0%8==0 && r.unwrap().1%8==0 && r.unwrap().2%8==0 &&
                r.unwrap().2 as int+8<=tp as int+TCB_BYTES
{if tp==0 || tp%8!=0 || tp>usize::MAX-160{None}else{Some((tp+136,tp+144,tp+152))}}

#[inline(always)]
pub(super) fn module_address(module:usize,offset:usize,start:usize,size:usize)->(r:usize)
    ensures (r!=0)==(module==1 && offset<size && start!=0 && start as int+offset<=usize::MAX),
        r!=0 ==> r as int==start as int+offset && start<=r && (r as int)<start as int+size
{
    if module!=1 || offset>=size || start==0 || offset>usize::MAX-start {0}
    else {start+offset}
}

#[inline(always)]
#[allow(clippy::manual_is_multiple_of)]
pub(super) fn key_table(tp:usize)->(r:usize)
    ensures r!=0 ==> r as int==tp as int+KEYS_OFFSET &&
                       r as int+2048<=tp as int+TCB_BYTES && r%8==0
{
    if tp==0 || tp%16!=0 || tp>usize::MAX-TCB_BYTES {0} else {
        proof {assert(((tp+320usize) as usize)%8usize==0usize) by(bit_vector)
            requires tp%16usize==0usize; }
        tp+KEYS_OFFSET
    }
}

#[inline(always)]
pub(super) fn host_error_offset(stack:usize)->(r:Option<usize>)
 ensures r.is_none()==(stack==0),
   r.is_some() ==> r.unwrap()==160 && r.unwrap()%4==0 && r.unwrap()+4<=TCB_BYTES
{if stack==0 {None}else{Some(160)}}

}

verus! {
#[cfg(target_arch = "x86_64")]
pub(crate) const LARGEFILE: i32 = 0o100000;
#[cfg(target_arch = "aarch64")]
pub(crate) const LARGEFILE: i32 = 0o400000;

pub(crate) struct OpenArgs {
    pub nr: usize,
    pub a: usize,
    pub b: usize,
    pub c: usize,
    pub d: usize,
}

#[inline(always)]
pub(crate) fn open_args(dir:Option<i32>, path:usize, flags:i32, mode:u32)->(r:OpenArgs)
    ensures
        match dir {
            None => r.nr==2 && r.a==path && r.b==(flags | LARGEFILE) as usize &&
                    r.c==mode as usize && r.d==0,
            Some(fd) => r.nr==257 && r.a==fd as usize && r.b==path &&
                        r.c==(flags | LARGEFILE) as usize && r.d==mode as usize,
        }
{
    match dir {
        None => OpenArgs { nr:2,a:path,b:(flags | LARGEFILE) as usize,c:mode as usize,d:0 },
        Some(fd) => {
            let fd_word=fd as usize;
            OpenArgs { nr:257,a:fd_word,b:path,c:(flags | LARGEFILE) as usize,d:mode as usize }
        }
    }
}
}
