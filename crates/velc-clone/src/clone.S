// The only code that runs on both sides of a caller-supplied child stack.
// __velc_clone_raw(func, stack, flags, arg, ptid, tls, ctid) -> raw result.
.pushsection .text.__velc_clone_raw,"ax",@progbits
.globl __velc_clone_raw
.hidden __velc_clone_raw
.type __velc_clone_raw,@function
__velc_clone_raw:
    and rsi, -16
    sub rsi, 16
    mov [rsi], rdi
    mov [rsi+8], rcx
    mov edi, edx
    mov rdx, r8
    mov r8, r9
    mov r10, [rsp+8]
    mov eax, 56
    syscall
    test eax, eax
    jz 1f
    ret
1:  xor ebp, ebp
    pop rax
    pop rdi
    call rax
    mov edi, eax
    mov eax, 60
    syscall
    ud2
.size __velc_clone_raw, .-__velc_clone_raw
.popsection
