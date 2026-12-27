// Scalar x87 implementations preserve the pinned musl hardware order.
.section .text.atanl,"ax",@progbits
.p2align 4
.globl atanl
.type atanl,@function
atanl:
    fld tbyte ptr [rsp+8]
    fld1
    fpatan
    ret
.size atanl,.-atanl

.section .text.atan2l,"ax",@progbits
.p2align 4
.globl atan2l
.type atan2l,@function
atan2l:
    fld tbyte ptr [rsp+8]
    fld tbyte ptr [rsp+24]
    fpatan
    ret
.size atan2l,.-atan2l

.section .text.cargl,"ax",@progbits
.p2align 4
.globl cargl
.type cargl,@function
cargl:
    fld tbyte ptr [rsp+24]
    fld tbyte ptr [rsp+8]
    fstp tbyte ptr [rsp+24]
    fstp tbyte ptr [rsp+8]
    jmp atan2l
.size cargl,.-cargl
.section .note.GNU-stack,"",@progbits
