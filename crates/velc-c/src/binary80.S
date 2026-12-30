.text
.hidden __velc_scale80, __velc_scale80_plan, __velc_classify80, __velc_sign80, __velc_copy_sign80
// SysV x86_64: binary80 memory args at rsp+8 and rsp+24. Return via ST0.
.macro entry name
.section .text.\name,"ax",@progbits
.globl \name
.type \name,@function
\name:
.cfi_startproc
.endm
.macro done name
.cfi_endproc
.size \name, .-\name
.endm
entry __signbitl
    movzx edi, word ptr [rsp+16]
    jmp __velc_sign80
done __signbitl
entry __fpclassifyl
    mov rdi, [rsp+8]
    movzx esi, word ptr [rsp+16]
    jmp __velc_classify80
done __fpclassifyl
entry copysignl
    movzx edi, word ptr [rsp+16]
    movzx esi, word ptr [rsp+32]
    sub rsp, 8
.cfi_adjust_cfa_offset 8
    call __velc_copy_sign80
    mov word ptr [rsp+24], ax
    fld tbyte ptr [rsp+16]
    add rsp, 8
.cfi_adjust_cfa_offset -8
    ret
done copysignl
entry ldexpl
    jmp scalbnl
done ldexpl
entry scalbnl
    movsxd rdi, edi
    jmp __velc_scale80
done scalbnl
entry scalblnl
    jmp __velc_scale80
done scalblnl
// The value is where the caller of scalbnl or scalblnl has put it.
entry __velc_scale80
    sub rsp, 24
.cfi_adjust_cfa_offset 24
    call __velc_scale80_plan
    mov edx, eax
    shr edx, 16
    mov rcx, rax
    shr rcx, 32
    movabs rsi, 0x8000000000000000
    mov [rsp], rsi
    fld tbyte ptr [rsp+32]
    test ecx, ecx
    jz .Lfinal
    mov word ptr [rsp+8], dx
.Lstage:
    fld tbyte ptr [rsp]
    fmulp st(1), st(0)
    dec ecx
    jnz .Lstage
.Lfinal:
    mov word ptr [rsp+8], ax
    fld tbyte ptr [rsp]
    fmulp st(1), st(0)
    add rsp, 24
.cfi_adjust_cfa_offset -24
    ret
done __velc_scale80
.purgem done
.section .note.GNU-stack,"",@progbits
