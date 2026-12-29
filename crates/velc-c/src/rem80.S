// x87 FPREM/FPREM1 loop semantics and SysV AMD64 long double transport
// match musl 1.2.6 x86_64; MIT notices and source hashes accompany this leaf.
.text

.macro native_remainder name, step
.section .text.\name,"ax",@progbits
.p2align 4
.globl \name
.type \name,@function
\name:
    fld tbyte ptr [rsp+24]
    fld tbyte ptr [rsp+8]
1:
    \step
    fnstsw ax
    test ah, 4
    jnz 1b
    fstp st(1)
    ret
.size \name, .-\name
.endm

native_remainder fmodl, fprem
native_remainder remainderl, fprem1

.section .text.remquol,"ax",@progbits
.p2align 4
.globl remquol
.type remquol,@function
remquol:
    fld tbyte ptr [rsp+24]
    fld tbyte ptr [rsp+8]
1:
    fprem1
    fnstsw ax
    test ah, 4
    jnz 1b
    fstp st(1)
    movzx esi, ax
    mov dl, byte ptr [rsp+17]
    xor dl, byte ptr [rsp+33]
    // The internal helper is verified integer-only and returns without
    // touching ST0, where the long-double remainder remains live.
    jmp {write_quotient}
.size remquol, .-remquol

.section .note.GNU-stack,"",@progbits
