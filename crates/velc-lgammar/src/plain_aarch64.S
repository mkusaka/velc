// Match musl's preemptible strong/weak data aliases. The caller's COPY or
// GLOB_DAT and the provider's GLOB_DAT must agree on the physical object.
.text
.weak lgamma_r
.set lgamma_r, __lgamma_r
.weak lgammaf_r
.set lgammaf_r, __lgammaf_r
.hidden __lgamma_r
.hidden __lgammaf_r
.hidden __velc_gamma_sin, __velc_gamma_cos
.hidden __velc_lgamma_sindf, __velc_lgamma_cosdf

.section .text.lgamma,"ax",%progbits
.globl lgamma
.type lgamma,%function
lgamma:
    adrp x0, :got:__signgam
    ldr x0, [x0, :got_lo12:__signgam]
    b __lgamma_r
.size lgamma, .-lgamma

.section .text.lgammaf,"ax",%progbits
.globl lgammaf
.type lgammaf,%function
lgammaf:
    adrp x0, :got:__signgam
    ldr x0, [x0, :got_lo12:__signgam]
    b __lgammaf_r
.size lgammaf, .-lgammaf

.bss
.p2align 2
.globl __signgam
.type __signgam,%object
.size __signgam,4
__signgam:
    .zero 4
.weak signgam
.type signgam,%object
.set signgam,__signgam
.size signgam,4
.section .note.GNU-stack,"",%progbits
