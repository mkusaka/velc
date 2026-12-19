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
.hidden __velc_child_start
.hidden __pthread_create
.hidden __pthread_join
.hidden __pthread_exit
.hidden __velc_self
.hidden __velc_equal
.hidden __velc_detach
.hidden __velc_tryjoin
.hidden __velc_timejoin
.weak pthread_self
.set pthread_self, __velc_self
.weak pthread_equal
.set pthread_equal, __velc_equal
.weak pthread_create
.set pthread_create, __pthread_create
.weak pthread_join
.set pthread_join, __pthread_join
.weak pthread_exit
.set pthread_exit, __pthread_exit
.weak pthread_detach
.set pthread_detach, __velc_detach
.weak pthread_tryjoin_np
.set pthread_tryjoin_np, __velc_tryjoin
.weak pthread_timedjoin_np
.set pthread_timedjoin_np, __velc_timejoin
.weak thrd_current
.set thrd_current, __velc_self
.weak thrd_equal
.set thrd_equal, __velc_equal
.weak thrd_detach
.set thrd_detach, __velc_detach
