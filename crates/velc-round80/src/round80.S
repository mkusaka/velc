.section .rodata
.p2align 2
.Lr80toint: .long 0x5f000000
.Lr80half: .long 0x3f000000
.Lr80nhalf: .long 0xbf000000
.section .text.roundl,"ax",@progbits
.globl roundl
.type roundl,@function
roundl:
.cfi_startproc
    sub rsp,40
.cfi_adjust_cfa_offset 40
    movzx edi,word ptr [rsp+56]
    call {plan}
    movzx ecx,al
    and eax,3
    fld tbyte ptr [rsp+48]
    cmp eax,2
    je .Lr80ret
    test ecx,4
    jz .Lr80pos
    fchs
.Lr80pos:
    fld dword ptr [rip+.Lr80toint]
    fld st(1)
    fadd st(0),st(1)
    test eax,eax
    jz .Lr80tiny
    fsubrp st(1),st(0)
    fsub st(0),st(1)
    fadd st(1),st(0)
    fld dword ptr [rip+.Lr80half]
    fxch st(1)
    fcomi st(0),st(1)
    fstp st(1)
    jbe .Lr80second
    fstp st(0)
    fld1
    fsubp st(1),st(0)
    jmp .Lr80sign
.Lr80second:
    fld dword ptr [rip+.Lr80nhalf]
    fcomip st(0),st(1)
    fstp st(0)
    jb .Lr80sign
    fld1
    faddp st(1),st(0)
.Lr80sign:
    test ecx,4
    jz .Lr80ret
    fchs
.Lr80ret:
    add rsp,40
.cfi_adjust_cfa_offset -40
    ret
.Lr80tiny:
.cfi_adjust_cfa_offset 40
    fstp st(1)
    fstp st(1)
    fstp tbyte ptr [rsp]
    fldz
    fld tbyte ptr [rsp+48]
    fmulp st(1),st(0)
    jmp .Lr80ret
.cfi_endproc
.size roundl,.-roundl
.macro int_round name
.section .text.\name,"ax",@progbits
.globl \name
.type \name,@function
\name:
.cfi_startproc
    sub rsp,40
.cfi_adjust_cfa_offset 40
    mov rax,[rsp+48]
    mov rdx,[rsp+56]
    mov [rsp],rax
    mov [rsp+8],rdx
    call roundl
    fnstcw word ptr [rsp+30]
    movzx edi,word ptr [rsp+30]
    call {cw}
    mov [rsp+28],ax
    fldcw word ptr [rsp+28]
    fistp qword ptr [rsp+16]
    fldcw word ptr [rsp+30]
    mov rax,[rsp+16]
    add rsp,40
.cfi_adjust_cfa_offset -40
    ret
.cfi_endproc
.size \name,.-\name
.endm
int_round lroundl
int_round llroundl
.section .text.nearbyintl,"ax",@progbits
.globl nearbyintl
.type nearbyintl,@function
nearbyintl:
.cfi_startproc
    sub rsp,40
.cfi_adjust_cfa_offset 40
    fnstsw ax
    movzx edi,ax
    stmxcsr [rsp+24]
    mov esi,[rsp+24]
    call {preserve}
    mov [rsp+28],al
    mov rax,[rsp+48]
    mov rdx,[rsp+56]
    mov [rsp],rax
    mov [rsp+8],rdx
    call rintl
    cmp byte ptr [rsp+28],0
    jne .Ln80ret
    fstp tbyte ptr [rsp+16]
    mov edi,32
    call feclearexcept
    fld tbyte ptr [rsp+16]
.Ln80ret:
    add rsp,40
.cfi_adjust_cfa_offset -40
    ret
.cfi_endproc
.size nearbyintl,.-nearbyintl
.section .note.GNU-stack,"",@progbits
