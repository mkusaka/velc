/* Binary80 SysV stack operand and ST0 return, reproducing musl v1.2.6
 * src/math/x86_64/asinl.s and acosl.s. See LICENSE-INVTRIG80-MUSL.
 * (1+y)*(1-y) is formed in the active x87 precision and rounding mode.
 * Neither FSQRT nor FPATAN is a machine-checked arithmetic operation. */
.text
.macro inv_angle name, complement
.section .text.\name,"ax",@progbits
.globl \name
.type \name,@function
\name:
    fld tbyte ptr [rsp+8]
    fld st(0)
    fld1
    fsubr st(1), st(0)
    fadd st(0), st(2)
    fmulp st(1), st(0)
    fsqrt
.if \complement
    fabs
    fxch st(1)
.endif
    fpatan
    ret
.size \name,.-\name
.endm
inv_angle asinl,0
inv_angle acosl,1
