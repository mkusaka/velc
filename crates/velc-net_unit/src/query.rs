//! Constructs a question in caller memory only. No lookup, configuration or transport.
use super::caller::{Room, at, head, limited};
use core::arch::global_asm;
use core::ffi::c_char;
use vstd::prelude::*;

global_asm!(
    ".hidden __res_mkquery",
    ".weak res_mkquery",
    ".set res_mkquery,__res_mkquery"
);

unsafe extern "C" {
    fn clock_gettime(id: i32, time: *mut Time) -> i32;
}

verus! {
#[repr(C)]
struct Time {sec:i64,nsec:i64}

#[derive(Clone,Copy)]
struct Fields { size: usize, opcode: u8, kind: u8, class: u8 }

fn query_fields(op:i32,class:i32,kind:i32,wire:i32,cap:i32)->(r:Option<Fields>)
    ensures r.is_some()==(0<=op<=15 && 0<=class<=255 && 0<=kind<=255 && 1<=wire<=255 && wire as int+16<=cap),
        r.is_some() ==> {
         let p=r.unwrap();
         &&& 17<=p.size<=271 && p.size as int==wire as int+16 && p.size<=cap
         &&& p.opcode as int==8*op as int+1 && p.class as int==class && p.kind as int==kind
        }
{
    if !(0..=15).contains(&op) || !(0..=255).contains(&class)
        || !(0..=255).contains(&kind) || !(1..=255).contains(&wire) || cap<wire+16 {None}
    else {Some(Fields{size:(wire+16) as usize,opcode:(8*op+1) as u8,kind:kind as u8,class:class as u8})}
}

fn time_id(n:i64)->(r:Option<u16>)
    ensures r.is_some()==(0<=n<1_000_000_000),
        r.is_some() ==> r.unwrap() as int==(n as int+n as int/65536)%65536
{
    if !(0..1_000_000_000).contains(&n) {return None;}
    let v=n as u32;
    Some(((v+v/65536)%65536) as u16)
}

/// The run of non-dot bytes from `at` to the next dot or the end.
spec fn run(s:Seq<u8>,at:int,n:int,len:u8)->bool {
    &&& at+len<=n
    &&& at+len==n || s[at+len]==46
    &&& forall|j:int| at<=j<at+len ==> #[trigger] s[j]!=46
}

/// The first name cannot refer to an earlier name. Walk backwards so each
/// dot can be replaced by the length to its right without a table of labels.
fn plain(q:&mut [u8;272],s:&[u8])->(r:i32)
    ensures r==-1 || {
        let n=if s.len()>0 && s@[s.len()-1]==46 {s.len()-1} else {s.len() as int};
        &&& 1<=r<=255 && final(q)@[11+r]==0
        &&& if n==0 {r==1} else {
            &&& r==n+2 && 1<=final(q)@[12]<=63 && run(s@,0,n,final(q)@[12])
            &&& forall|j:int| 0<=j<n ==> {
                let b=#[trigger] final(q)@[13+j];
                if s@[j]==46 {1<=b<=63 && run(s@,j+1,n,b)} else {b==s@[j]}
            }
        }
    },
{
    let mut n=s.len();
    if n>0 && s[n-1]==46 {n-=1;}
    if n>253 {return -1;}
    if n==0 {q[12]=0;return 1;}
    q[13+n]=0;
    let mut i=n;
    let mut len=0u8;
    while i>0
        invariant i<=n<=253, n<=s.len(), q@[13+n]==0, len<=63, run(s@,i as int,n as int,len),
            forall|j:int| i<=j<n ==> {
                let b=#[trigger] q@[13+j];
                if s@[j]==46 {1<=b<=63 && run(s@,j+1,n as int,b)} else {b==s@[j]}
            },
        decreases i,
    {
        i-=1;
        let b=*at(s,i);
        if b==46 {
            if len==0 {return -1;}
            q[13+i]=len;
            len=0;
        }else{
            if len==63 {return -1;}
            q[13+i]=b;
            len+=1;
        }
    }
    if len==0 {return -1;}
    q[12]=len;
    (n+2) as i32
}

// Leave the entire question name and all spare bytes intact.
fn finish_packet(q:&mut [u8;272],f:Fields,id:u16)
    requires 17<=f.size<=271
    ensures final(q)[0] as int*256+final(q)[1] as int==id as int,
      final(q)[2]==f.opcode, final(q)[3]==32,
      final(q)[4]==0,final(q)[5]==1,
      forall |i:int|6<=i<12 ==> #[trigger] final(q)[i]==0,
      forall |i:int|12<=i<f.size as int-4 ==> #[trigger] final(q)[i]==old(q)[i],
      final(q)[f.size as int-4]==0,final(q)[f.size as int-3]==f.kind,
      final(q)[f.size as int-2]==0,final(q)[f.size as int-1]==f.class,
      forall |i:int|f.size<=i<272 ==> #[trigger] final(q)[i]==old(q)[i]
{
    q[0]=(id/256) as u8;q[1]=(id%256) as u8;
    q[2]=f.opcode;q[3]=32;q[4]=0;q[5]=1;
    q[6]=0;q[7]=0;q[8]=0;q[9]=0;q[10]=0;q[11]=0;
    q[f.size-4]=0;q[f.size-3]=f.kind;q[f.size-2]=0;q[f.size-1]=f.class;
}

/// Completes the question whose name has `wire` bytes from offset 12 on, and
/// stores it. The result is its length, or -1.
fn question(mut q:[u8;272],op:i32,class:i32,kind:i32,wire:i32,mut dest:Room<'_,u8>)->(r:i32)
    ensures r==-1 || 17<=r<=271 && r<=dest.all().len(),
{
    let room=if dest.len()>0x7fff_ffff {0x7fff_ffff} else {dest.len() as i32};
    let Some(fields)=query_fields(op,class,kind,wire,room) else {return -1;};
    let Some(id)=now() else {return -1;};
    finish_packet(&mut q,fields,id);
    dest.copy(head(&q,fields.size));
    fields.size as i32
}
/// An identifier from the clock.
fn now()->Option<u16> {
    let mut time=Time {sec:0,nsec:0};
    if clock(&mut time)!=0 {None} else {time_id(time.nsec)}
}
/// `clock_gettime` of the real time.
#[verifier::external_body]
#[inline(always)]
fn clock(time:&mut Time)->i32 {
    // SAFETY: a live structure.
    unsafe {clock_gettime(0,time)}
}
}

/// # Safety
/// Name is a readable C string, destination is writable for the admitted
/// returned extent. The two legacy data arguments are never read.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __res_mkquery(
    op: i32,
    name: *const c_char,
    class: i32,
    kind: i32,
    _data: *const u8,
    _len: i32,
    _rr: *const u8,
    dest: *mut u8,
    cap: i32,
) -> i32 {
    let mut q = [0u8; 272];
    // SAFETY: the caller's C string. Finish reading it before touching dest.
    let wire = plain(&mut q, unsafe { limited(name.cast(), 255) });
    if cap < 0 {
        return -1;
    }
    // SAFETY: the contract.
    let dest = unsafe { Room::new(dest, cap as usize) };
    question(q, op, class, kind, wire, dest)
}
