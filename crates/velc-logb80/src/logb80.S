.section .text.ilogbl,"ax",@progbits
.globl ilogbl
.type ilogbl,@function
ilogbl:
    mov rdi,[rsp+8]
    movzx esi,word ptr [rsp+16]
    jmp {ilogb_raw}
.size ilogbl,.-ilogbl
.section .text.logbl,"ax",@progbits
.globl logbl
.type logbl,@function
logbl:
    .cfi_startproc
    sub rsp,40
    .cfi_adjust_cfa_offset 40
    fld tbyte ptr [rsp+48]
    fstp tbyte ptr [rsp]
    call __fpclassifyl
    add rsp,16
    .cfi_adjust_cfa_offset -16
    fld tbyte ptr [rsp+32]
    cmp eax,1
    jle .Lsquare_nonfinite
    fldz
    fxch st(1)
    fucomi st(0),st(1)
    fstp st(1)
    jp .Lfinite
    jne .Lfinite
    fmul st(0),st(0)
    fld1
    fchs
    fdivrp st(1),st(0)
    jmp .Ldone
.Lsquare_nonfinite:
    fmul st(0),st(0)
    jmp .Ldone
.Lfinite:
    sub rsp,16
    .cfi_adjust_cfa_offset 16
    fstp tbyte ptr [rsp]
    call ilogbl
    mov dword ptr [rsp+28],eax
    fild dword ptr [rsp+28]
    add rsp,16
    .cfi_adjust_cfa_offset -16
.Ldone:
    add rsp,24
    .cfi_adjust_cfa_offset -24
    ret
    .cfi_endproc
.size logbl,.-logbl
.section .note.GNU-stack,"",@progbits
