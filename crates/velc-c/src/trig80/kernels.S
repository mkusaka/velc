/* Private binary80 x87 polynomial kernels, musl v1.2.6 __sinl.c and __cosl.c
 * with the SunSoft terms in LICENSE-SUN and 2008 Steven G. Kargl,
 * David Schultz and Bruce D. Evans attribution. */
.section .text.trig80,"ax",@progbits
.macro step coeff, z
    fmul st(0),st(\z)
    fadd qword ptr [rip+\coeff]
.endm
.type .Lvelc_owned_sin_kernel80,@function
.Lvelc_owned_sin_kernel80:
    // Keep the exact binary80 x, x*x and x*(x*x) on the register stack.
    // No arithmetic reassociation or changed coefficient order.
    fld tbyte ptr [rsp+8]
    fld st(0)
    fmul st(0),st(0)
    fld st(0)
    fmul st(0),st(2)
    fld qword ptr [rip+.Ls8]
    step .Ls7,2
    step .Ls6,2
    step .Ls5,2
    step .Ls4,2
    step .Ls3,2
    step .Ls2,2
    test edi,edi
    jnz .Lsin_tail
    fmul st(0),st(2)
    fld tbyte ptr [rip+.Ls1]
    faddp st(1),st(0)
    fmul st(0),st(1)
    fstp st(2)
    fstp st(0)
    faddp st(1),st(0)
    ret
.Lsin_tail:
    fmul st(0),st(1)
    fld tbyte ptr [rsp+24]
    fmul dword ptr [rip+.Ltrig80_half]
    fsubrp st(1),st(0)
    fmul st(0),st(2)
    fld tbyte ptr [rsp+24]
    fsubp st(1),st(0)
    fld tbyte ptr [rip+.Ls1]
    fmul st(0),st(2)
    fsubp st(1),st(0)
    fstp st(2)
    fstp st(0)
    fsubp st(1),st(0)
    ret
.size .Lvelc_owned_sin_kernel80,.-.Lvelc_owned_sin_kernel80
.type .Lvelc_owned_cos_kernel80,@function
.Lvelc_owned_cos_kernel80:
    fld tbyte ptr [rsp+8]
    fmul st(0),st(0)
    fld qword ptr [rip+.Lc7]
    step .Lc6,1
    step .Lc5,1
    step .Lc4,1
    step .Lc3,1
    step .Lc2,1
    fmul st(0),st(1)
    fld tbyte ptr [rip+.Lc1]
    faddp st(1),st(0)
    fmul st(0),st(1)
    fld st(1)
    fmul dword ptr [rip+.Ltrig80_half]
    fld1
    fsub st(0),st(1)
    // Stack: w0, hz, r, z. Preserve the compensated leading expression.
    fld1
    fsub st(0),st(1)
    fsub st(0),st(2)
    fxch st(3)
    fmul st(0),st(4)
    fld tbyte ptr [rsp+8]
    fld tbyte ptr [rsp+24]
    fmulp st(1),st(0)
    fsubp st(1),st(0)
    faddp st(3),st(0)
    fstp st(3)
    fstp st(0)
    faddp st(1),st(0)
    ret
.size .Lvelc_owned_cos_kernel80,.-.Lvelc_owned_cos_kernel80
.section .rodata.trig80,"a",@progbits
.align 16
.Ls1:
    .quad 0xaaaaaaaaaaaaaaab
    .short 0xbffc
.Lc1:
    .quad 0xaaaaaaaaaaaaaa9b
    .short 0x3ffa
.Ltrig80_half:
    .long 0x3f000000
.align 8
.Ls2:
    .quad 0x3f81111111111111
.Ls3:
    .quad 0xbf2a01a01a019f81
.Ls4:
    .quad 0x3ec71de3a55560f7
.Ls5:
    .quad 0xbe5ae64564f16cad
.Ls6:
    .quad 0x3de61242b90243b5
.Ls7:
    .quad 0xbd6ae42ebd1b2e00
.Ls8:
    .quad 0x3ce79372ea0b3f64
.align 8
.Lc2:
    .quad 0xbf56c16c16c16c10
.Lc3:
    .quad 0x3efa01a01a018e22
.Lc4:
    .quad 0xbe927e4fb7602f22
.Lc5:
    .quad 0x3e21eed8caaeccf1
.Lc6:
    .quad 0xbda9393412bd1529
.Lc7:
    .quad 0x3d2aac9d9af5c43e

// The logarithmic gamma reflection has already reduced its input; neither
// entry goes through the public trigonometric range reducers.
.globl __velc_lgammal_sin
.hidden __velc_lgammal_sin
.type __velc_lgammal_sin,@function
.set __velc_lgammal_sin,.Lvelc_owned_sin_kernel80
.globl __velc_lgammal_cos
.hidden __velc_lgammal_cos
.type __velc_lgammal_cos,@function
.set __velc_lgammal_cos,.Lvelc_owned_cos_kernel80
