# System V x86-64: the only code that crosses a kernel stack switch.
# The child's 16-byte-aligned stack contains no parent return address.
.pushsection .text.__velc_thread_launch,"ax",@progbits
.global __velc_thread_launch
.hidden __velc_thread_launch
.type __velc_thread_launch,@function
__velc_thread_launch:
    mov r10, rcx
    mov eax, 56
    syscall
    test rax,rax
    jz .Lchild
    ret
.Lchild:
    xor ebp, ebp
    mov rdi, r8
    call __velc_child_start
    ud2
.size __velc_thread_launch, . - __velc_thread_launch
.popsection

# No memory operation, function call or return after the unmap begins.
# Ordinary user signals have already been blocked. Disable the kernel
# clear-tid address before releasing a detached thread's private storage.
.pushsection .text.__velc_unmap_exit,"ax",@progbits
.global __velc_unmap_exit
.hidden __velc_unmap_exit
.type __velc_unmap_exit,@function
__velc_unmap_exit:
    mov r8, rdi
    mov r9, rsi
    mov r10, rdx
    mov rsi, rcx
    xor edi, edi
    mov eax, 218
    syscall
    test rax,rax
    js .Lexit
    test rsi,rsi
    jz .Lthreadarea
    mov rdi,r10
    mov eax,11
    syscall
.Lthreadarea:
    mov rdi,r8
    mov rsi,r9
# The private static ABI enters after the detached-thread setup. Its caller
# already owns the retirement prerequisites; the shared leaf does not return.
.global __unmapself
.type __unmapself,@function
__unmapself:
    mov eax,11
    syscall
.Lexit:
    xor edi,edi
    mov eax,60
    syscall
    ud2
.size __velc_unmap_exit, . - __velc_unmap_exit
.popsection
