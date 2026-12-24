// The only code that runs on both sides of a caller-supplied child stack.
// __velc_clone_raw(func, stack, flags, arg, ptid, tls, ctid) -> raw result.
.pushsection .text.__velc_clone_raw,"ax",%progbits
.globl __velc_clone_raw
.hidden __velc_clone_raw
.type __velc_clone_raw,%function
__velc_clone_raw:
    and x1, x1, #-16
    stp x0, x3, [x1, #-16]!
    mov w0, w2
    mov x2, x4
    mov x3, x5
    mov x4, x6
    mov x8, #220
    svc #0
    cbz x0, .Lvelc_clone_child
    ret
.Lvelc_clone_child:
    mov x29, #0
    mov x30, #0
    ldp x1, x0, [sp], #16
    blr x1
    mov x8, #93
    svc #0
    brk #1
.size __velc_clone_raw, . - __velc_clone_raw
.popsection
