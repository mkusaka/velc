//! SysV x86-64 variadic argument vectors. For asynchronous callers, the
//! uncommon large-vector path talks directly to the kernel, never malloc.
use super::{__environ, Strings, execve, execvp, linux_errno, raw, set_errno};
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::{arch::global_asm, ffi::c_char, ptr};
use vstd::prelude::*;

#[cfg(target_arch = "x86_64")]
global_asm!(
    r#"
.global execl,execle,execlp
.type execl,@function
.type execle,@function
.type execlp,@function
.section .text.execl,"ax",@progbits
execl:
xor eax,eax
jmp .Lvelc_exec_args
.size execl,.-execl
.section .text.execle,"ax",@progbits
execle:
mov eax,1
jmp .Lvelc_exec_args
.size execle,.-execle
.section .text.execlp,"ax",@progbits
execlp:
mov eax,2
jmp .Lvelc_exec_args
.size execlp,.-execlp
.section .text.velc_exec_list,"ax",@progbits
.Lvelc_exec_args:
.cfi_startproc
sub rsp,40
.cfi_adjust_cfa_offset 40
mov [rsp],rdx
mov [rsp+8],rcx
mov [rsp+16],r8
mov [rsp+24],r9
lea rcx,[rsp+48]
mov rdx,rsp
mov r8d,eax
call __velc_exec_list
add rsp,40
.cfi_adjust_cfa_offset -40
ret
.cfi_endproc
.hidden __velc_exec_list
"#
);
#[cfg(target_arch = "aarch64")]
global_asm!(
    r#"
.section .text.velc_exec_list,"ax",%progbits
.global execl,execle,execlp
.type execl,%function
.type execle,%function
.type execlp,%function
.section .text.execl,"ax",%progbits
execl:
mov w9,#0
b .Lvelc_exec_args
.size execl,.-execl
.section .text.execle,"ax",%progbits
execle:
mov w9,#1
b .Lvelc_exec_args
.size execle,.-execle
.section .text.execlp,"ax",%progbits
execlp:
mov w9,#2
b .Lvelc_exec_args
.size execlp,.-execlp
.section .text.velc_exec_list,"ax",%progbits
.Lvelc_exec_args:
.cfi_startproc
stp x29,x30,[sp,#-64]!
.cfi_adjust_cfa_offset 64
.cfi_rel_offset x29,0
.cfi_rel_offset x30,8
mov x29,sp
stp x2,x3,[sp,#16]
stp x4,x5,[sp,#32]
stp x6,x7,[sp,#48]
add x2,sp,#16
add x3,sp,#64
mov w4,w9
bl __velc_exec_list
ldp x29,x30,[sp],#64
.cfi_adjust_cfa_offset -64
.cfi_restore x29
.cfi_restore x30
ret
.cfi_endproc
.hidden __velc_exec_list
"#
);

verus! {
#[cfg(target_arch = "x86_64")]
pub(super) fn lane(n:usize)->(r:(bool,usize))
    ensures r.0==(n<4),r.0 ==> r.1==n && r.1<4,!r.0 ==> r.1 as int+4==n
{if n<4 {(true,n)}else{(false,n-4)}}
#[cfg(target_arch = "aarch64")]
pub(super) fn lane(n:usize)->(r:(bool,usize))
    ensures r.0==(n<6),r.0 ==> r.1==n && r.1<6,!r.0 ==> r.1 as int+6==n
{if n<6 {(true,n)}else{(false,n-6)}}

// Two additional entries are argv[0] and the terminating null. The kernel
// already rejects more than MAX_ARG_STRINGS argument pointers.
pub(super) fn plan(extra:usize)->(r:Option<(usize,u64,bool)>)
    ensures r.is_some()==(extra<2147483647),
        r.is_some() ==> r.unwrap().0 as int==extra as int+2 &&
          r.unwrap().1 as int==8*r.unwrap().0 as int &&
          r.unwrap().2==(r.unwrap().0<=16) && r.unwrap().1<=17179869184u64
{
    if extra>=2147483647{return None;}
    Some((extra+2,8u64*((extra as u64)+2),extra<=14))
}
// The C/assembly adapter gives the physical register/stack windows. The
// production copy loop below checks the complete resulting argv image.
fn assemble(first:*const c_char,gp:&[*const c_char],stk:&[*const c_char],out:&mut [*const c_char],null:*const c_char)
    requires
      gp.len()<=6, gp.len()+stk.len()+2==old(out).len(),
    ensures
      final(out).len()==old(out).len(),final(out)@[0]==first,final(out)@[final(out).len()-1]==null,
      forall|j:int|0<=j<gp.len() ==> #[trigger] final(out)@[j+1]==gp@[j],
      forall|j:int|0<=j<stk.len() ==> #[trigger] final(out)@[gp.len()+1+j]==stk@[j],
{
    let Some(head)=out.get_mut(0) else{return;};*head=first;let mut i=0usize;
    while i<gp.len()
        invariant i<=gp.len(),out.len()==old(out).len(),gp.len()+stk.len()+2==out.len(),out@[0]==first,
                  forall|j:int|0<=j<i ==> #[trigger] out@[j+1]==gp@[j],
        decreases gp.len()-i
    {let Some(value)=gp.get(i) else{return;};let Some(slot)=out.get_mut(i+1) else{return;};*slot = *value;i+=1;}
    let mut j=0usize;
    while j<stk.len()
        invariant j<=stk.len(),out.len()==old(out).len(),gp.len()+stk.len()+2==out.len(),out@[0]==first,
                  forall|k:int|0<=k<gp.len() ==> #[trigger] out@[k+1]==gp@[k],
                  forall|k:int|0<=k<j ==> #[trigger] out@[gp.len()+1+k]==stk@[k],
        decreases stk.len()-j
    {let Some(value)=stk.get(j) else{return;};let Some(slot)=out.get_mut(gp.len()+1+j) else{return;};*slot = *value;j+=1;}
    let end=out.len()-1;let Some(last)=out.get_mut(end) else{return;};*last=null;
}
}
unsafe fn arg(reg: Strings, spill: Strings, n: usize) -> *const c_char {
    let (g, k) = lane(n);
    unsafe {
        if g {
            reg.add(k).read()
        } else {
            spill.add(k).read()
        }
    }
}
fn region(bytes: usize) -> usize {
    let r;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall",inlateout("rax") 9usize=>r,in("rdi") 0usize,in("rsi") bytes,in("rdx") 3usize,in("r10") 0x22usize,in("r8") usize::MAX,in("r9") 0usize,lateout("rcx") _,lateout("r11") _, options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            r = crate::arch::syscall(
                crate::arch::Word::word(9usize),
                crate::arch::Word::word(0usize),
                crate::arch::Word::word(bytes),
                crate::arch::Word::word(3usize),
                crate::arch::Word::word(0x22usize),
                crate::arch::Word::word(usize::MAX),
                crate::arch::Word::word(0usize),
            ) as _;
        }
    }
    r
}
/// # Safety
/// The assembly callers supply a valid ABI save area and a null-terminated C
/// argument list. For execle an additional valid envp follows its null.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_exec_list(
    file: *const c_char,
    first: *const c_char,
    regs: Strings,
    stack: Strings,
    mode: u32,
) -> i32 {
    let mut n = 0usize;
    while !unsafe { arg(regs, stack, n) }.is_null() {
        if n >= 2147483646 {
            set_errno(7);
            return -1;
        }
        n += 1;
    }
    let Some((len, bytes, local)) = plan(n) else {
        set_errno(7);
        return -1;
    };
    let mut small = [ptr::null::<c_char>(); 16];
    let out = if local {
        small.as_mut_ptr()
    } else {
        let addr = region(bytes as usize);
        let e = linux_errno(addr);
        if e != 0 {
            set_errno(e);
            return -1;
        }
        ptr::with_exposed_provenance_mut::<*const c_char>(addr)
    };
    // A fresh anonymous mapping is zero-initialized; local slots are
    // initialized nulls. No access outside the declared C source windows.
    #[cfg(target_arch = "x86_64")]
    let g = n.min(4);
    #[cfg(target_arch = "aarch64")]
    let g = n.min(6);
    unsafe {
        assemble(
            first,
            core::slice::from_raw_parts(regs, g),
            core::slice::from_raw_parts(stack, n - g),
            core::slice::from_raw_parts_mut(out, len),
            ptr::null(),
        );
    }
    let result = unsafe {
        match mode {
            1 => execve(file, out, arg(regs, stack, n + 1).cast()),
            2 => execvp(file, out),
            _ => execve(file, out, __environ),
        }
    };
    if !local {
        raw(11, out.expose_provenance(), bytes as usize, 0, 0);
    }
    result
}
