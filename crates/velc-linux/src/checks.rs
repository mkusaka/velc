use vstd::prelude::*;
verus! {
#[cfg(target_arch = "x86_64")]
pub const LARGEFILE: usize = 0x8000;
#[cfg(target_arch = "aarch64")]
pub const LARGEFILE: usize = 0x20000;
pub const EINVAL: i32 = 22;
pub const ENOMEM: i32 = 12;
pub const ENOENT: i32 = 2;
pub const ENAMETOOLONG: i32 = 36;
pub const ELOOP: i32 = 40;
pub const EPERM: i32 = 1;
pub const PATH_MAX: usize = 4096;
pub const PAGE: usize = 4096;
pub const LOOP_MAX: usize = 40;
pub const ERR_START: usize = usize::MAX - 4094;



#[derive(Clone,Copy)]
pub enum LegacyConf { Online, Configured, Total, Available }
pub fn legacy_conf(k:LegacyConf)->(r:i32)
    ensures r==match k{LegacyConf::Online=>84i32,LegacyConf::Configured=>83i32,
        LegacyConf::Total=>85i32,LegacyConf::Available=>86i32}
{match k{LegacyConf::Online=>84,LegacyConf::Configured=>83,LegacyConf::Total=>85,LegacyConf::Available=>86}}
// Linux x86-64 syscall ABI. Register transport and the kernel stay outside
// these contracts; the native entry points consume these plans verbatim.
#[inline(always)]
pub fn prctl_words(option: i32, a: usize, b: usize, c: usize, d: usize) -> (r: [usize; 6])
    ensures r == [157usize, option as usize, a, b, c, d]
{
    [157, option as usize, a, b, c, d]
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
pub fn arch_prctl_words(option: i32, arg: usize) -> (r: [usize; 3])
    ensures r == [158usize, option as usize, arg]
{
    [158, option as usize, arg]
}

#[inline(always)]
pub fn personality_words(persona: usize) -> (r: [usize; 2])
    ensures r == [135usize, persona]
{
    [135, persona]
}

pub fn sysinfo_plan(out:usize)->(r:[usize;4])
    ensures r==[99usize,out,0usize,0usize]
{[99,out,0,0]}
pub enum ExtraConf { Constant(i64), Memory(bool), Existing }
/// The names of `sysconf` whose answer is a constant, and the two about memory.
#[inline(always)]
pub fn extra_conf(name:i32)->(r:ExtraConf)
    ensures match name {
        5 | 10 | 13 | 14 | 23 | 24 | 27 | 34 | 35 | 42 | 43 | 48..=52 | 69 | 70 | 76 | 80 |
            81 | 87 | 88 | 92 | 95 | 97..=100 | 125 | 126 | 128..=131 | 160 | 161 | 165 |
            168..=172 | 175..=177 | 179 | 181..=184 | 237 | 238 | 240..=245 | 247 | 248 => matches!(r,ExtraConf::Constant(-1)),
        25 | 174 | 246 => matches!(r,ExtraConf::Constant(0)),
        7 | 8 | 91 | 93 | 94 | 127 | 155 | 157 | 178 | 239 => matches!(r,ExtraConf::Constant(1)),
        40 => matches!(r,ExtraConf::Constant(2)),
        73 => matches!(r,ExtraConf::Constant(4)),
        6 => matches!(r,ExtraConf::Constant(6)),
        109 => matches!(r,ExtraConf::Constant(20)),
        31 => matches!(r,ExtraConf::Constant(30)),
        3 | 72 => matches!(r,ExtraConf::Constant(32)),
        173 => matches!(r,ExtraConf::Constant(40)),
        36 | 38 => matches!(r,ExtraConf::Constant(99)),
        2 => matches!(r,ExtraConf::Constant(100)),
        74 => matches!(r,ExtraConf::Constant(128)),
        44 | 180 => matches!(r,ExtraConf::Constant(255)),
        32 | 71 => matches!(r,ExtraConf::Constant(256)),
        89 | 90 => matches!(r,ExtraConf::Constant(700)),
        39 => matches!(r,ExtraConf::Constant(1000)),
        60 => matches!(r,ExtraConf::Constant(1024)),
        37 | 75 => matches!(r,ExtraConf::Constant(2048)),
        28 => matches!(r,ExtraConf::Constant(32768)),
        0 => matches!(r,ExtraConf::Constant(131072)),
        9 | 11 | 12 | 15..=22 | 29 | 46 | 47 | 67 | 68 | 77..=79 | 82 | 132 | 133 |
            137..=139 | 149 | 153 | 154 | 159 | 164 | 235 | 236 => matches!(r,ExtraConf::Constant(200809)),
        26 | 33 => matches!(r,ExtraConf::Constant(2147483647)),
        85=>matches!(r,ExtraConf::Memory(false)),
        86=>matches!(r,ExtraConf::Memory(true)),
        _=>matches!(r,ExtraConf::Existing),
    }
{
    match name {
        5 | 10 | 13 | 14 | 23 | 24 | 27 | 34 | 35 | 42 | 43 | 48..=52 | 69 | 70 | 76 | 80 |
            81 | 87 | 88 | 92 | 95 | 97..=100 | 125 | 126 | 128..=131 | 160 | 161 | 165 |
            168..=172 | 175..=177 | 179 | 181..=184 | 237 | 238 | 240..=245 | 247 | 248 => ExtraConf::Constant(-1),
        25 | 174 | 246 => ExtraConf::Constant(0),
        7 | 8 | 91 | 93 | 94 | 127 | 155 | 157 | 178 | 239 => ExtraConf::Constant(1),
        40 => ExtraConf::Constant(2),
        73 => ExtraConf::Constant(4),
        6 => ExtraConf::Constant(6),
        109 => ExtraConf::Constant(20),
        31 => ExtraConf::Constant(30),
        3 | 72 => ExtraConf::Constant(32),
        173 => ExtraConf::Constant(40),
        36 | 38 => ExtraConf::Constant(99),
        2 => ExtraConf::Constant(100),
        74 => ExtraConf::Constant(128),
        44 | 180 => ExtraConf::Constant(255),
        32 | 71 => ExtraConf::Constant(256),
        89 | 90 => ExtraConf::Constant(700),
        39 => ExtraConf::Constant(1000),
        60 => ExtraConf::Constant(1024),
        37 | 75 => ExtraConf::Constant(2048),
        28 => ExtraConf::Constant(32768),
        0 => ExtraConf::Constant(131072),
        9 | 11 | 12 | 15..=22 | 29 | 46 | 47 | 67 | 68 | 77..=79 | 82 | 132 | 133 |
            137..=139 | 149 | 153 | 154 | 159 | 164 | 235 | 236 => ExtraConf::Constant(200809),
        26 | 33 => ExtraConf::Constant(2147483647),
        85=>ExtraConf::Memory(false),
        86=>ExtraConf::Memory(true),
        _=>ExtraConf::Existing,
    }
}
#[inline(always)]
pub fn memory_pages(total:u64, free:u64, buffers:u64, unit:u32, available:bool, page:u64)->(r:i64)
    requires page>=4096,
    ensures 0<=r<4503599627370496,
        r as int==((if available {(free as int+buffers as int)%18446744073709551616int}
                      else{total as int})*(if unit==0 {1int}else{unit as int})
                       %18446744073709551616int)/(page as int)
{
    let selected=if available {free.wrapping_add(buffers)}else{total};
    let bytes=selected.wrapping_mul(unit.max(1) as u64);
    let pages=bytes/page;
    proof {
        vstd::arithmetic::div_mod::lemma_div_is_ordered_by_denominator(bytes as int,4096,page as int);
    }
    pages as i64
}
#[cfg(target_arch = "x86_64")]
#[inline(always)]
pub fn signal_stack(frame:usize,recommended:bool)->(r:i64)
    ensures r as int==(if frame<1024 {1024int}else{frame as int}
                         +(if recommended{7168int}else{1024int}))%4294967296int
{
    let full=frame.max(1024); let f=(full as u64%4294967296u64) as u32;
    let add=if recommended{7168u32}else{1024u32};
    let out=f.wrapping_add(add);
    proof {
        vstd::arithmetic::div_mod::lemma_add_mod_noop(full as int,add as int,4294967296);
    }
    out as i64
}
#[cfg(target_arch = "aarch64")]
#[inline(always)]
pub fn signal_stack(frame:usize,recommended:bool)->(r:i64)
    ensures r as int==(if frame<5120 {5120int}else{frame as int}
                         +(if recommended{7168int}else{1024int}))%4294967296int
{
    let full=frame.max(5120); let f=(full as u64%4294967296u64) as u32;
    let add=if recommended{7168u32}else{1024u32};
    let out=f.wrapping_add(add);
    proof {
        vstd::arithmetic::div_mod::lemma_add_mod_noop(full as int,add as int,4294967296);
    }
    out as i64
}

#[inline(always)]
pub fn error(r: usize) -> (e: i32)
    ensures if r >= ERR_START { 1 <= e <= 4095 && r as int + e as int == usize::MAX as int + 1 } else { e == 0 }
{
    if r >= ERR_START { (usize::MAX - r + 1) as i32 } else { 0 }
}

#[inline(always)]
pub fn mmap_validate(n: usize, offset: i64) -> (e: i32)
    ensures e == if offset & 4095 != 0 { EINVAL }
        else if n >= isize::MAX as usize { ENOMEM } else { 0 },
{
    if offset & 4095 != 0 { EINVAL }
    else if n >= isize::MAX as usize { ENOMEM }
    else { 0 }
}

// The x86-64 variadic ingress clears the raw fifth register if not supplied.
#[inline(always)]
pub fn mremap_plan(new_len:usize,flags:i32,fifth:usize)->(r:Result<usize,i32>)
    ensures r==if new_len>=isize::MAX as usize {Err(ENOMEM)}
        else {Ok(if flags&2!=0 {fifth}else{0})}
{
    if new_len>=isize::MAX as usize{Err(ENOMEM)}
    else{Ok(if flags&2!=0{fifth}else{0})}
}

#[inline(always)]
pub fn mmap_errno(e: i32, base: usize, flags: i32) -> (r: i32)
    ensures r == if e == EPERM && base == 0 && flags & 0x20 != 0 && flags & 0x10 == 0 { ENOMEM } else { e },
{
    if e == EPERM && base == 0 && flags & 0x20 != 0 && flags & 0x10 == 0 { ENOMEM } else { e }
}

pub struct Protect { pub start: usize, pub length: usize }

/// The whole pages of a range. As in musl a range that wraps around is not an
/// error here, and the kernel gets the length modulo the address space.
#[inline(always)]
pub fn protect_pages(addr: usize, n: usize, page: usize) -> (p: Protect)
    requires page >= PAGE, page % PAGE == 0,
    ensures
        p.start % page == 0, p.start % PAGE == 0, p.length % PAGE == 0,
        p.start <= addr, (addr as int) < p.start as int + page as int,
        addr as int + n as int + page as int - 1 <= usize::MAX as int ==> {
            &&& p.length % page == 0
            &&& p.start as int + p.length as int >= addr as int + n as int
            &&& (p.start as int + p.length as int - addr as int - n as int) < page
            &&& p.start as int + p.length as int <= usize::MAX as int
        },
{
    let last = addr.wrapping_add(n).wrapping_add(page - 1);
    proof {
        whole_pages(addr as int, page as int);
        whole_pages(last as int, page as int);
    }
    let start = addr - addr % page;
    let end = last - last % page;
    let length = end.wrapping_sub(start);
    proof {
        vstd::layout::unsigned_int_max_values();
        if addr as int + n as int + page as int - 1 <= usize::MAX as int {
            assert(last == addr + n + (page - 1));
            assert(end >= start);
            assert(length == end - start);
            vstd::arithmetic::div_mod::lemma_sub_mod_noop(end as int, start as int, page as int);
            vstd::arithmetic::div_mod::lemma_small_mod(0, page as nat);
        }
    }
    assert(usize::MAX as int == 0xffff_ffff || usize::MAX as int == 0xffff_ffff_ffff_ffff);
    assert(length % 4096 == 0);
    Protect { start, length }
}

proof fn whole_pages(x: int, page: int)
    requires 0 <= x, page > 0, page % 4096 == 0,
    ensures (x - x % page) % page == 0, (x - x % page) % 4096 == 0, 0 <= x % page < page, x % page <= x,
{
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod(x, page);
    vstd::arithmetic::div_mod::lemma_mod_multiples_basic(x / page, page);
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod(page, 4096);
    let k = (x / page) * (page / 4096);
    assert(x - x % page == k * 4096) by (nonlinear_arith)
        requires x == page * (x / page) + x % page, page == 4096 * (page / 4096), k == (x / page) * (page / 4096);
    assert(x - x % page == (x / page) * page) by (nonlinear_arith) requires x == page * (x / page) + x % page;
    vstd::arithmetic::div_mod::lemma_mod_multiples_basic(k, 4096);
    vstd::arithmetic::div_mod::lemma_mod_decreases(x as nat, page as nat);
}

#[inline(always)]
pub fn fcntl_arg(cmd: i32, arg: usize) -> (r: usize)
    ensures r == if cmd == 4 { arg | LARGEFILE } else { arg },
{
    if cmd == 4 { arg | LARGEFILE } else { arg }
}

#[inline(always)]
pub fn long_limit(value: u64) -> (r: i64)
    ensures r == if value == u64::MAX { -1i64 }
        else if value > i64::MAX as u64 { i64::MAX } else { value as i64 },
{
    if value == u64::MAX { -1i64 }
    else if value > i64::MAX as u64 { i64::MAX }
    else { value as i64 }
}

pub enum CwdSize { Allocate, UseUser, Invalid }
#[inline(always)]
pub fn cwd_size(out_is_null: bool, n: usize) -> (r: CwdSize)
    ensures matches!(r, CwdSize::Allocate) <==> out_is_null,
        matches!(r, CwdSize::Invalid) <==> !out_is_null && n == 0,
{
    if out_is_null { CwdSize::Allocate }
    else if n == 0 { CwdSize::Invalid }
    else { CwdSize::UseUser }
}

#[inline(always)]
pub fn cwd_result(n: usize, cap: usize, first: u8) -> (r: bool)
    ensures r <==> n > 1 && n <= cap && first == b'/',
{
    n > 1 && n <= cap && first == b'/'
}

#[inline(always)]
pub fn extent(prefix: usize, suffix: usize) -> (r: Option<usize>)
    ensures match r {
        Some(n) => n < PATH_MAX && n as int == prefix as int + suffix as int,
        None => prefix as int + suffix as int >= PATH_MAX,
    }
{
    if prefix >= PATH_MAX || suffix >= PATH_MAX - prefix { None }
    else { Some(prefix + suffix) }
}

#[inline(always)]
pub fn symlink_step(old: usize) -> (r: Option<usize>)
    ensures match r {
        Some(n) => n as int == old as int + 1 && n < LOOP_MAX,
        None => old as int + 1 >= LOOP_MAX,
    },
{
    if old >= LOOP_MAX - 1 { None } else { Some(old + 1) }
}

pub fn skip_slashes(s: &[u8], start: usize) -> (r: usize)
    requires start <= s.len(),
    ensures start <= r <= s.len(),
        forall|i:int| start <= i < r ==> #[trigger] s[i] == b'/',
        r < s.len() ==> s[r as int] != b'/',
{
    let mut p = start;
    while p < s.len() && s[p] == b'/'
        invariant start <= p <= s.len(),
            forall|i:int| start <= i < p ==> #[trigger] s[i] == b'/',
        decreases s.len() - p,
    {
        p += 1;
    }
    p
}

pub fn component_end(s: &[u8], start: usize) -> (r: usize)
    requires start <= s.len(),
    ensures start <= r <= s.len(),
        forall|i:int| start <= i < r ==> #[trigger] s[i] != b'/',
        r < s.len() ==> s[r as int] == b'/',
{
    let mut p = start;
    while p < s.len() && s[p] != b'/'
        invariant start <= p <= s.len(),
            forall|i:int| start <= i < p ==> #[trigger] s[i] != b'/',
        decreases s.len() - p,
    {
        p += 1;
    }
    p
}

pub fn parent_len(s: &[u8], root: usize) -> (r: usize)
    requires root <= s.len(),
    ensures root <= r <= s.len(),
        r > root ==> s[r as int] == b'/',
        forall|i:int| r < i < s.len() ==> #[trigger] s[i] != b'/',
{
    let mut p = s.len();
    while p != 0 && p > root && p-1 < s.len() && s[p-1] != b'/'
        invariant root <= p <= s.len(),
            forall|i:int| p <= i < s.len() ==> #[trigger] s[i] != b'/',
        decreases p - root,
    {
        p -= 1;
    }
    if p > root { p - 1 } else { p }
}

#[inline(always)]
#[allow(clippy::len_zero)] // Verus uses the same slice length expression.
pub fn leading_root(s: &[u8]) -> (r: usize)
    ensures
        r == if s.len() == 0 || s[0] != b'/' { 0usize }
        else if s.len() >= 2 && s[1] == b'/' && (s.len() < 3 || s[2] != b'/') { 2 }
        else { 1 },
        r <= s.len(),
{
    if s.len() == 0 || s[0] != b'/' { 0 }
    else if s.len() >= 2 && s[1] == b'/' && (s.len() < 3 || s[2] != b'/') { 2 }
    else { 1 }
}

/// Where a link of `len` bytes starts so that it ends at `room`, where the rest
/// of the path begins. A link that fills the room may have been cut off.
#[inline(always)]
pub fn splice(len: usize, room: usize) -> (r: Option<usize>)
    ensures
        match r {
            Some(start) => 0 < start && start as int + len as int == room as int,
            None => len >= room,
        },
{
    if len >= room { None } else { Some(room - len) }
}

pub enum FcntlPlan { Owner, Duplicate, Direct }
#[inline(always)]
pub fn fcntl_plan(cmd: i32) -> (r: FcntlPlan)
    ensures
        matches!(r,FcntlPlan::Owner) <==> cmd == 9,
        matches!(r,FcntlPlan::Duplicate) <==> cmd == 1030,
        matches!(r,FcntlPlan::Direct) <==> cmd != 9 && cmd != 1030,
{
    match cmd {
        9 => FcntlPlan::Owner,
        1030 => FcntlPlan::Duplicate,
        _ => FcntlPlan::Direct,
    }
}

pub open spec fn ones_in_bits(byte: u8, bits: nat) -> nat
    decreases bits,
{
    if bits == 0 { 0 }
    else { (byte % 2) as nat + ones_in_bits(byte / 2,(bits - 1) as nat) }
}

pub fn ones8(byte: u8) -> (r: usize)
    ensures r as nat == ones_in_bits(byte,8), r <= 8,
{
    let mut rem = byte;
    let mut bits = 8usize;
    let mut total = 0usize;
    while bits > 0
        invariant bits <= 8,
            total as int + bits as int <= 8,
            ones_in_bits(rem,bits as nat) + total as nat == ones_in_bits(byte,8),
        decreases bits,
    {
        let bit = rem % 2;
        let next = rem / 2;
        let left = bits - 1;
        reveal_with_fuel(ones_in_bits,2);
        assert(ones_in_bits(rem,bits as nat) == bit as nat + ones_in_bits(next,left as nat));
        total += bit as usize;
        rem = next;
        bits = left;
    }
    total
}

pub open spec fn bit_prefix(s: Seq<u8>, len: nat) -> nat
    recommends len <= s.len(),
    decreases len,
{
    if len == 0 { 0 }
    else { bit_prefix(s,(len - 1) as nat) + ones_in_bits(s[len as int - 1],8) }
}

pub fn affinity_count(set: &[u8]) -> (r: usize)
    requires set.len() <= 128,
    ensures r as nat == bit_prefix(set@,set.len() as nat),
        r as int <= set.len() as int * 8,
{
    let mut p = 0;
    let mut total = 0;
    while p < set.len()
        invariant p <= set.len(), set.len() <= 128,
            total as int <= p as int * 8,
            total as nat == bit_prefix(set@,p as nat),
        decreases set.len() - p,
    {
        let v = ones8(set[p]);
        let next = p + 1;
        reveal_with_fuel(bit_prefix,2);
        assert(bit_prefix(set@,next as nat) == bit_prefix(set@,p as nat) + v as nat);
        p = next;
        total += v;
    }
    total
}
}
