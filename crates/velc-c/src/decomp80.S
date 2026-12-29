.section .rodata
.p2align 2
.Lp120: .long 0x7b800000
.Lp63: .long 0x5f000000
.section .text.frexpl,"ax",@progbits
.globl frexpl
.type frexpl,@function
frexpl:
.cfi_startproc
    sub rsp,56
.cfi_adjust_cfa_offset 56
    mov [rsp+32],rdi
    fld tbyte ptr [rsp+64]
    fld st(0)
    fstp tbyte ptr [rsp+16]
    movzx edi,word ptr [rsp+72]
    call {frexp_plan}
    mov rdx,rax
    shr rdx,48
    test edx,edx
    je .Lfsmall
    fstp st(0)
    cmp edx,2
    je .Lforiginal
    mov word ptr [rsp+24],ax
    fld tbyte ptr [rsp+16]
    shr rax,16
    mov rdi,[rsp+32]
    mov [rdi],eax
    jmp .Lfret
.Lfsmall:
    fldz
    fxch st(1)
    fucomip st(0),st(1)
    fstp st(0)
    jp .Lfscale
    jne .Lfscale
    mov rdi,[rsp+32]
    mov dword ptr [rdi],0
.Lforiginal:
    fld tbyte ptr [rsp+64]
.Lfret:
    add rsp,56
.cfi_adjust_cfa_offset -56
    ret
.Lfscale:
.cfi_adjust_cfa_offset 56
    fld tbyte ptr [rsp+64]
    fmul dword ptr [rip+.Lp120]
    sub rsp,16
.cfi_adjust_cfa_offset 16
    fstp tbyte ptr [rsp]
    mov rdi,[rsp+48]
    call frexpl
    mov rdi,[rsp+48]
    sub dword ptr [rdi],120
    add rsp,16
.cfi_adjust_cfa_offset -16
    jmp .Lfret
.cfi_endproc
.size frexpl,.-frexpl

.section .text.modfl,"ax",@progbits
.globl modfl
.type modfl,@function
modfl:
.cfi_startproc
    sub rsp,56
.cfi_adjust_cfa_offset 56
    mov [rsp+32],rdi
    movzx edi,word ptr [rsp+72]
    call {modf_plan}
    movzx eax,al
    mov [rsp+40],eax
    mov ecx,eax
    and eax,3
    jz .Lmsmall
    cmp eax,2
    je .Lmlarge
    fld dword ptr [rip+.Lp63]
    fld tbyte ptr [rsp+64]
    test ecx,4
    jnz .Lmneg
    fadd st(0),st(1)
    fsubrp st(1),st(0)
    fld tbyte ptr [rsp+64]
    fsubp st(1),st(0)
    jmp .Lmcompare
.Lmneg:
    fsubr st(0),st(1)
    fsubrp st(1),st(0)
    fld tbyte ptr [rsp+64]
    faddp st(1),st(0)
.Lmcompare:
    fldz
    fxch st(1)
    fcomi st(0),st(1)
    fstp st(1)
    jp .Lmadjust_sign
    je .Lmexact
    jbe .Lmadjust_sign
    fld1
    fsubp st(1),st(0)
.Lmadjust_sign:
    test dword ptr [rsp+40],4
    jnz .Lmwrite_frac
    fchs
.Lmwrite_frac:
    fld st(0)
    fchs
    fld tbyte ptr [rsp+64]
    faddp st(1),st(0)
    mov rdi,[rsp+32]
    fstp tbyte ptr [rdi]
    jmp .Lmret
.Lmexact:
    fstp st(0)
    fld tbyte ptr [rsp+64]
    mov rdi,[rsp+32]
    fstp tbyte ptr [rdi]
    jmp .Lmzero
.Lmlarge:
    fld tbyte ptr [rsp+64]
    fld st(0)
    mov rdi,[rsp+32]
    fstp tbyte ptr [rdi]
    fstp tbyte ptr [rsp+16]
    mov rdi,[rsp+16]
    movzx esi,word ptr [rsp+24]
    call {stored_nan}
    test al,al
    jnz .Lmoriginal
.Lmzero:
    fldz
    test dword ptr [rsp+40],4
    jz .Lmret
    fchs
    jmp .Lmret
.Lmsmall:
    fldz
    test ecx,4
    jz .Lmsmallstore
    fchs
.Lmsmallstore:
    mov rdi,[rsp+32]
    fstp tbyte ptr [rdi]
.Lmoriginal:
    fld tbyte ptr [rsp+64]
.Lmret:
    add rsp,56
.cfi_adjust_cfa_offset -56
    ret
.cfi_endproc
.size modfl,.-modfl
.section .note.GNU-stack,"",@progbits
