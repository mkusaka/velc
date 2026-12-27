.text
.hidden __velc_next_toward64, __velc_next_toward32
.macro toward name, internal
.section .text.\name,"ax",@progbits
.globl \name
.type \name,@function
\name:
.cfi_startproc
    // x stays in xmm0; binary80 occupies a 16-byte SysV memory argument.
    lea rdi, [rsp+8]
    jmp \internal
.cfi_endproc
.size \name, .-\name
.endm
toward nexttoward, __velc_next_toward64
toward nexttowardf, __velc_next_toward32
.section .note.GNU-stack,"",@progbits
