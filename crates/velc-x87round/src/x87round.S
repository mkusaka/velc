.text
.macro unary name, ins
.section .text.\name,"ax",@progbits
.globl \name
.type \name,@function
\name:
.cfi_startproc
    fld tbyte ptr [rsp+8]
    \ins
    ret
.cfi_endproc
.size \name,.-\name
.endm
unary fabsl, fabs
unary sqrtl, fsqrt
unary rintl, frndint
.macro integer name
.section .text.\name,"ax",@progbits
.globl \name
.type \name,@function
\name:
.cfi_startproc
    fld tbyte ptr [rsp+8]
    fistp qword ptr [rsp-16]
    mov rax,[rsp-16]
    ret
.cfi_endproc
.size \name,.-\name
.endm
integer lrintl
integer llrintl
.macro controlled name, mode
.section .text.\name,"ax",@progbits
.globl \name
.type \name,@function
\name:
.cfi_startproc
    fld tbyte ptr [rsp+8]
    sub rsp,24
.cfi_adjust_cfa_offset 24
    fstcw word ptr [rsp]
    movzx edi,word ptr [rsp]
    mov esi,\mode
    call {word}
    mov word ptr [rsp+2],ax
    fldcw word ptr [rsp+2]
    frndint
    fldcw word ptr [rsp]
    add rsp,24
.cfi_adjust_cfa_offset -24
    ret
.cfi_endproc
.size \name,.-\name
.endm
controlled floorl,1
controlled ceill,2
controlled truncl,3
.section .note.GNU-stack,"",@progbits
