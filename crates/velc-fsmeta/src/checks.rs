use vstd::prelude::*;
verus! {
pub const AT_FDCWD:i32=-100;
pub const AT_SYMLINK_NOFOLLOW:i32=0x100;
pub const EBADF:i32=9;
pub const EINVAL:i32=22;
pub const ERR_START:usize=usize::MAX-4094;

#[inline(always)]
pub fn raw_errno(raw:usize)->(r:i32)
    ensures if raw>=ERR_START { 1<=r<=4095 && raw as int + r as int==usize::MAX as int+1 } else {r==0}
{
    if raw>=ERR_START { (usize::MAX-raw+1) as i32 } else { 0 }
}

pub enum ChownCall { Follow, NoFollow, Descriptor, At }
#[inline(always)]
pub fn chown_number(k:ChownCall)->(r:usize)
    ensures r==match k {ChownCall::Follow=>92usize,ChownCall::NoFollow=>94usize,
        ChownCall::Descriptor=>93usize,ChownCall::At=>260usize},
{
    match k {ChownCall::Follow=>92,ChownCall::NoFollow=>94,ChownCall::Descriptor=>93,ChownCall::At=>260}
}

#[inline(always)]
pub fn owner_arg(value:u32)->(r:u64)
    ensures r as int==value as int, value==u32::MAX ==> r==4294967295u64,
{ value as u64 }

#[inline(always)]
pub fn needs_probe(result:usize)->(r:bool)
    ensures r <==> result>=ERR_START && result as int+EBADF as int==usize::MAX as int+1,
{ raw_errno(result)==EBADF }

#[inline(always)]
pub fn probe_success(result:usize)->(r:bool)
    ensures r <==> result<ERR_START,
{ raw_errno(result)==0 }

#[inline(always)]
pub fn digit(v:u32)->(r:(u32,u8))
    ensures r.0==v/10, b'0'<=r.1<=b'9', v as int==10*r.0 as int+r.1 as int-b'0' as int,
{
    let q=v/10;
    let d=v%10;
    assert(v as int==10*q as int+d as int);
    (q,b'0'+d as u8)
}

pub open spec fn fd_bound(depth:usize) -> u32 {
    if depth==0 {4294967295u32}
    else if depth==1 {429496729}
    else if depth==2 {42949672}
    else if depth==3 {4294967}
    else if depth==4 {429496}
    else if depth==5 {42949}
    else if depth==6 {4294}
    else if depth==7 {429}
    else if depth==8 {42}
    else if depth==9 {4}
    else {0}
}

pub open spec fn proc_prefix(s:Seq<u8>) -> bool {
    s[0]==b'/' && s[1]==b'p' && s[2]==b'r' && s[3]==b'o' && s[4]==b'c' && s[5]==b'/'
    && s[6]==b's' && s[7]==b'e' && s[8]==b'l' && s[9]==b'f' && s[10]==b'/'
    && s[11]==b'f' && s[12]==b'd' && s[13]==b'/'
}

pub open spec fn scale10(n:nat)->int
    decreases n,
{
    if n==0 {1} else {10*scale10((n-1) as nat)}
}
pub open spec fn little_dec(s:Seq<u8>,n:nat)->int
    recommends n<=s.len(),
    decreases n,
{
    if n==0 {0}
    else { little_dec(s,(n-1) as nat)+(s[n as int-1] as int-b'0' as int)*scale10((n-1) as nat) }
}
pub proof fn same_decimal(a:Seq<u8>,b:Seq<u8>,n:nat)
    requires n<=a.len(), n<=b.len(), forall|i:int| 0<=i<n ==> #[trigger] a[i]==#[trigger] b[i],
    ensures little_dec(a,n)==little_dec(b,n),
    decreases n,
{
    if n!=0 {
        same_decimal(a,b,(n-1) as nat);
        assert(a[n as int-1]==b[n as int-1]);
    }
}
pub struct ProcFd {
    pub bytes:[u8;25],pub end:usize,
    #[allow(dead_code)] pub reverse_digits:Ghost<Seq<u8>>,
}

pub fn proc_fd(fd:u32)->(r:ProcFd)
    ensures proc_prefix(r.bytes@), 14<r.end<25, r.bytes@[r.end as int]==0,
        forall|i:int| 14<=i<r.end ==> b'0'<= #[trigger] r.bytes@[i] <=b'9',
        r.end>15 ==> r.bytes@[14]!=b'0',
        fd==0 ==> r.end==15 && r.bytes@[14]==b'0',
        r.reverse_digits@.len()==10,
        little_dec(r.reverse_digits@,(r.end-14) as nat)==fd as int,
        forall|i:int| 14<=i<r.end ==> #[trigger] r.bytes@[i]
            ==r.reverse_digits@[r.end as int-i-1],
{
    let mut rev=[0u8;10];
    let mut n=0;
    let mut val=fd;
    while n<10 && (n==0 || val!=0)
        invariant n<=10, val<=fd_bound(n),
            n==0 ==> val==fd,
            little_dec(rev@,n as nat)+val as int*scale10(n as nat)==fd as int,
            forall|i:int| 0<=i<n ==> b'0'<= #[trigger] rev@[i] <=b'9',
            n>1 && val==0 ==> rev@[n as int-1]!=b'0',
            fd==0 ==> val==0 && n<=1 && (n==1 ==> rev@[0]==b'0'),
        decreases 10-n,
    {
        let (q,d)=digit(val);
        let ghost before=rev@;
        rev[n]=d;
        proof {
            same_decimal(before,rev@,n as nat);
            let next=(n+1) as nat;
            let power=scale10(n as nat);
            let old_sum=little_dec(before,n as nat);
            assert(scale10(next)==10*power);
            assert(little_dec(rev@,next)==old_sum+(d as int-b'0' as int)*power);
            assert(q as int*scale10(next)+little_dec(rev@,next)==fd as int) by(nonlinear_arith)
                requires val as int==10*q as int+d as int-b'0' as int,
                    scale10(next)==10*power, little_dec(rev@,next)==old_sum+(d as int-b'0' as int)*power,
                    old_sum+val as int*power==fd as int
            {}
            assert(q<=fd_bound((n+1) as usize));
            if n>0 { assert(val>0); }
        }
        n+=1;
        val=q;
    }
    assert(val==0);
    let mut bytes=[
        b'/',b'p',b'r',b'o',b'c',b'/',b's',b'e',b'l',b'f',b'/',b'f',b'd',b'/',
        0,0,0,0,0,0,0,0,0,0,0,
    ];
    let mut i=0;
    while i<n && i<10
        invariant i<=n<=10, n>0, proc_prefix(bytes@), bytes@[14+n as int]==0,
            forall|k:int| 14<=k<14+i ==> #[trigger] bytes@[k]==rev@[n as int-(k-14)-1],
            forall|k:int| 0<=k<n ==> b'0'<= #[trigger] rev@[k]<=b'9',
            n>1 ==> rev@[n as int-1]!=b'0',
            fd==0 ==> n==1 && rev@[0]==b'0',
        decreases n-i,
    {
        if n-i-1<10 && 14+i<25 {
            bytes[14+i]=rev[n-i-1];
        }
        i+=1;
    }
    proof {
        assert(i==n);
        assert(bytes@[14]==rev@[n as int-1]);
        assert(little_dec(rev@,n as nat)==fd as int);
        assert forall|j:int| 14<=j<14+n implies b'0'<= #[trigger] bytes@[j] <=b'9' by {
            assert(bytes@[14+(j-14)]==rev@[n as int-(j-14)-1]);
        }
    }
    ProcFd{bytes,end:14+n,reverse_digits:Ghost(rev@)}
}

#[repr(C)]
pub struct Timeval { pub sec:i64,pub usec:i64 }
#[repr(C)]
pub struct Timespec { pub sec:i64,pub nsec:i64 }
#[repr(C)]
pub struct Utimbuf { pub atime:i64,pub mtime:i64 }

#[inline(always)]
#[allow(clippy::manual_range_contains)]
pub fn nano(us:i64)->(r:Option<i64>)
    ensures match r {
        Some(n)=> 0<=us<1_000_000 && n as int==us as int*1000 && 0<=n<1_000_000_000,
        None=> us<0 || us>=1_000_000,
    },
{
    if 0<=us && us<1_000_000 { Some(us*1000) } else { None }
}

#[allow(clippy::question_mark)]
pub fn timeval_pair(t:&[Timeval;2])->(r:Option<[Timespec;2]>)
    ensures match r {
        Some(p)=> p@[0].sec==t@[0].sec && p@[1].sec==t@[1].sec
            && 0<=t@[0].usec<1_000_000 && 0<=t@[1].usec<1_000_000
            && p@[0].nsec as int==t@[0].usec as int*1000 && p@[1].nsec as int==t@[1].usec as int*1000
            && 0<=p@[0].nsec<1_000_000_000 && 0<=p@[1].nsec<1_000_000_000,
        None=> t@[0].usec<0 || t@[0].usec>=1_000_000 || t@[1].usec<0 || t@[1].usec>=1_000_000,
    },
{
    let Some(a)=nano(t[0].usec) else { return None; };
    let Some(m)=nano(t[1].usec) else { return None; };
    Some([Timespec{sec:t[0].sec,nsec:a}, Timespec{sec:t[1].sec,nsec:m}])
}

/// `futimes` and `lutimes` leave the range to the kernel, which looks at the
/// descriptor or the path first.
#[inline(always)]
pub fn timeval_unchecked(t:&[Timeval;2])->(r:[Timespec;2])
    ensures r@[0].sec==t@[0].sec && r@[1].sec==t@[1].sec,
        r@[0].nsec==t@[0].usec.wrapping_mul(1000) && r@[1].nsec==t@[1].usec.wrapping_mul(1000),
{
    [Timespec{sec:t[0].sec,nsec:t[0].usec.wrapping_mul(1000)},
     Timespec{sec:t[1].sec,nsec:t[1].usec.wrapping_mul(1000)}]
}

#[inline(always)]
pub fn utime_pair(t:&Utimbuf)->(r:[Timespec;2])
    ensures r@[0].sec==t.atime && r@[1].sec==t.mtime && r@[0].nsec==0 && r@[1].nsec==0,
{
    [Timespec{sec:t.atime,nsec:0}, Timespec{sec:t.mtime,nsec:0}]
}

pub enum TimeRoute { At, Path, Link, Fd }
pub struct TimeCall { pub fd:i32,pub flags:i32,pub use_path:bool }

#[inline(always)]
pub fn time_plan(api:TimeRoute,fd:i32)->(r:TimeCall)
    ensures
        r.fd==match api {TimeRoute::At|TimeRoute::Fd=>fd, _=>AT_FDCWD},
        r.flags==match api {TimeRoute::Link=>AT_SYMLINK_NOFOLLOW,_=>0i32},
        !r.use_path <==> matches!(api,TimeRoute::Fd),
{
    match api {
        TimeRoute::At=>TimeCall{fd,flags:0,use_path:true},
        TimeRoute::Path=>TimeCall{fd:AT_FDCWD,flags:0,use_path:true},
        TimeRoute::Link=>TimeCall{fd:AT_FDCWD,flags:AT_SYMLINK_NOFOLLOW,use_path:true},
        TimeRoute::Fd=>TimeCall{fd,flags:0,use_path:false},
    }
}

pub enum Writeback { Descriptor, Global, Filesystem }
#[inline(always)]
pub fn flush_number(which:Writeback)->(r:usize)
    ensures r==match which {Writeback::Descriptor=>75usize,Writeback::Global=>162usize,Writeback::Filesystem=>306usize},
{
    match which {Writeback::Descriptor=>75,Writeback::Global=>162,Writeback::Filesystem=>306}
}
}

verus! {
pub fn fd_exec_retry(raw:usize)->(r:bool)
  ensures r==(raw as int+38==usize::MAX as int+1)
{raw==usize::MAX-37}
pub fn fd_exec_errno(e:i32)->(v:i32)
  ensures v==if e==2{9i32}else{e}
{if e==2{9}else{e}}
}
