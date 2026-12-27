// Compatibility only: musl v1.2.6 narrows both input components to binary64,
// calls the respective owned double-complex function and widens its result.
// This deliberately does not claim binary80 complex numerical precision.
.text
.macro compat name, owner
.section .text.\name,"ax",@progbits
.p2align 4
.globl \name
.type \name,@function
\name:
    sub rsp, 24
    fld tbyte ptr [rsp+32]
    fstp qword ptr [rsp+8]
    fld tbyte ptr [rsp+48]
    movsd xmm0, qword ptr [rsp+8]
    fstp qword ptr [rsp+8]
    movsd xmm1, qword ptr [rsp+8]
    call \owner
    movsd qword ptr [rsp+8], xmm0
    fld qword ptr [rsp+8]
    movsd qword ptr [rsp+8], xmm1
    fld qword ptr [rsp+8]
    add rsp, 24
    fxch st(1)
    ret
.size \name, .-\name
.endm
compat csqrtl,csqrt
compat cexpl,cexp
compat csinhl,csinh
compat ccoshl,ccosh

// ccosl(z) = ccoshl(i*z), *before* narrowing.
.section .text.ccosl,"ax",@progbits
.globl ccosl
.type ccosl,@function
ccosl:
    fld tbyte ptr [rsp+8]
    fld tbyte ptr [rsp+24]
    fchs
    fstp tbyte ptr [rsp+8]
    fstp tbyte ptr [rsp+24]
    jmp ccoshl
.size ccosl, .-ccosl

// csinl(z) = -i*csinhl(i*z). Preserve the original real stack slot,
// and negate the eventual imaginary result in x87 after widening.
.section .text.csinl,"ax",@progbits
.globl csinl
.type csinl,@function
csinl:
    sub rsp,8
    fld tbyte ptr [rsp+32]
    push qword ptr [rsp+24]
    push qword ptr [rsp+24]
    fchs
    sub rsp,16
    fstp tbyte ptr [rsp]
    call csinhl
    add rsp,40
    fchs
    fxch st(1)
    ret
.size csinl, .-csinl
compat ctanhl,ctanh

// ctanl(z) = -i*ctanhl(i*z), rotating in x87 both before narrowing and after widening.
.section .text.ctanl,"ax",@progbits
.globl ctanl
.type ctanl,@function
ctanl:
    sub rsp,8
    fld tbyte ptr [rsp+32]
    push qword ptr [rsp+24]
    push qword ptr [rsp+24]
    fchs
    sub rsp,16
    fstp tbyte ptr [rsp]
    call ctanhl
    add rsp,40
    fchs
    fxch st(1)
    ret
.size ctanl, .-ctanl
.section .note.GNU-stack,"",@progbits
