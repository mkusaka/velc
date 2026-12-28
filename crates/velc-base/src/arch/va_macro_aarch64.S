// Variadic entry for Linux AArch64 (AAPCS64). All named arguments of these
// functions are integers or pointers, so only the count of consumed general
// registers varies. The va_list is passed by reference to our own copy.
// Frame: x29/x30 at 0, va_list at 16, x0-x7 at 48, q0-q7 at 112, total 240.
.macro entry name, vname, named
    .section .text.\name,"ax",%progbits
.p2align 4
.globl \name
.type \name,@function
\name:
.cfi_startproc
    stp x29, x30, [sp, #-240]!
.cfi_adjust_cfa_offset 240
.cfi_rel_offset x29, 0
.cfi_rel_offset x30, 8
    mov x29, sp
    stp x0, x1, [sp, #48]
    stp x2, x3, [sp, #64]
    stp x4, x5, [sp, #80]
    stp x6, x7, [sp, #96]
    stp q0, q1, [sp, #112]
    stp q2, q3, [sp, #144]
    stp q4, q5, [sp, #176]
    stp q6, q7, [sp, #208]
    add x9, sp, #240
    add x10, sp, #112
    stp x9, x10, [sp, #16]
    mov w11, #(-8 * (8 - \named))
    mov w12, #-128
    str x9, [sp, #32]
    stp w11, w12, [sp, #40]
    add x\named, sp, #16
    bl \vname
    ldp x29, x30, [sp], #240
.cfi_adjust_cfa_offset -240
.cfi_restore x29
.cfi_restore x30
    ret
.cfi_endproc
.size \name, .-\name
.endm
