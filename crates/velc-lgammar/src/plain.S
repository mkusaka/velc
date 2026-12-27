// Match musl's preemptible strong/weak data aliases. The caller's COPY or
// GLOB_DAT and the provider's GLOB_DAT must agree on the physical object.
.section .text.lgamma,"ax",@progbits
.globl lgamma
.type lgamma,@function
lgamma:
    mov rdi, qword ptr [rip + __signgam@GOTPCREL]
    jmp __lgamma_r
.size lgamma, .-lgamma

.section .text.lgammaf,"ax",@progbits
.globl lgammaf
.type lgammaf,@function
lgammaf:
    mov rdi, qword ptr [rip + __signgam@GOTPCREL]
    jmp __lgammaf_r
.size lgammaf, .-lgammaf

.bss
.p2align 2
.globl __signgam
.type __signgam,@object
.size __signgam,4
__signgam:
    .zero 4
.weak signgam
.type signgam,@object
.set signgam,__signgam
.size signgam,4
.section .note.GNU-stack,"",@progbits
