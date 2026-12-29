// AAPCS64: the only code that crosses a kernel stack switch.
// x0 flags, x1 stack, x2 parent tid, x3 child tid, x4 private thread record.
.pushsection .text.__velc_thread_launch,"ax",%progbits
.global __velc_thread_launch
.hidden __velc_thread_launch
.type __velc_thread_launch,%function
__velc_thread_launch:
    mov x9, x4
    add x10, x4, #{record}
    mov x4, x3
    mov x3, x10
    mov x8, #220
    svc 0
    cbz x0, .Lchild
    ret
.Lchild:
    mov x29, #0
    mov x30, #0
    mov x0, x9
    bl __velc_child_start
    brk #1
.size __velc_thread_launch, . - __velc_thread_launch
.popsection

// No memory operation, function call or return after the unmap begins.
// Ordinary user signals have already been blocked. Disable the kernel
// clear-tid address before releasing a detached thread's private storage.
.pushsection .text.__velc_unmap_exit,"ax",%progbits
.global __velc_unmap_exit
.hidden __velc_unmap_exit
.type __velc_unmap_exit,%function
__velc_unmap_exit:
    mov x9, x0
    mov x10, x1
    mov x11, x2
    mov x12, x3
    mov x0, #0
    mov x8, #96
    svc 0
    tbnz x0, #63, .Lexit
    cbz x12, .Lthreadarea
    mov x0, x11
    mov x1, x12
    mov x8, #215
    svc 0
.Lthreadarea:
    mov x0, x9
    mov x1, x10
// The private static ABI enters after the detached-thread setup. Its caller
// already owns the retirement prerequisites; the shared leaf does not return.
.global __unmapself
.type __unmapself,%function
__unmapself:
    mov x8, #215
    svc 0
.Lexit:
    mov x0, #0
    mov x8, #93
    svc 0
    brk #1
.size __velc_unmap_exit, . - __velc_unmap_exit
.popsection
