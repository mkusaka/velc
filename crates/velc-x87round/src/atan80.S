// Scalar x87 implementations preserve the pinned musl hardware order.
.text
.p2align 4
.globl atanl
.type atanl,@function
atanl:
    fld tbyte ptr [rsp+8]
    fld1
    fpatan
    ret
.size atanl,.-atanl

.p2align 4
.globl atan2l
.type atan2l,@function
atan2l:
    fld tbyte ptr [rsp+8]
    fld tbyte ptr [rsp+24]
    fpatan
    ret
.size atan2l,.-atan2l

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
