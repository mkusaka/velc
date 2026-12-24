/* Linux AArch64 AAPCS64; no C stack frames survive across a nonlocal jump.
 * Words 0-21 follow the musl jmp_buf: x19-x30, unused, sp, d8-d15.
 * sigsetjmp keeps the caller's x30 at 176, the mask at 184 and x19 at 192. */
.text
.macro export n
.globl \n
.type \n,%function
.endm
.section .text.setjmp,"ax",%progbits
.p2align 4
export setjmp
export _setjmp
export __setjmp
setjmp:
_setjmp:
__setjmp:
.Lsetjmp:
    stp x19, x20, [x0,#0]
    stp x21, x22, [x0,#16]
    stp x23, x24, [x0,#32]
    stp x25, x26, [x0,#48]
    stp x27, x28, [x0,#64]
    stp x29, x30, [x0,#80]
    mov x2, sp
    str x2, [x0,#104]
    stp d8, d9, [x0,#112]
    stp d10, d11, [x0,#128]
    stp d12, d13, [x0,#144]
    stp d14, d15, [x0,#160]
    mov x0, #0
    ret

.text
.p2align 4
export _longjmp
.set _longjmp, longjmp
export __velc_jump_resume
.hidden __velc_jump_resume
__velc_jump_resume:
    ldp x19, x20, [x0,#0]
    ldp x21, x22, [x0,#16]
    ldp x23, x24, [x0,#32]
    ldp x25, x26, [x0,#48]
    ldp x27, x28, [x0,#64]
    ldp x29, x30, [x0,#80]
    ldr x2, [x0,#104]
    mov sp, x2
    ldp d8, d9, [x0,#112]
    ldp d10, d11, [x0,#128]
    ldp d12, d13, [x0,#144]
    ldp d14, d15, [x0,#160]
    mov w0, w1
    ret

.section .text.siglongjmp,"ax",%progbits
export siglongjmp
siglongjmp:
    b longjmp
.size siglongjmp, .-siglongjmp

.section .text.sigsetjmp,"ax",%progbits
.p2align 4
export sigsetjmp
export __sigsetjmp
sigsetjmp:
__sigsetjmp:
    cbnz w1, 1f
    b .Lsetjmp
1:
    str x30, [x0,#176]
    str x19, [x0,#192]
    mov x19, x0
    bl .Lsetjmp
    /* Reached twice: x19 is the context after both returns. */
    mov w1, w0
    mov x0, x19
    ldr x30, [x0,#176]
    ldr x19, [x0,#192]
    b __sigsetjmp_tail

.hidden __sigsetjmp_tail
.section .note.GNU-stack,"",%progbits
