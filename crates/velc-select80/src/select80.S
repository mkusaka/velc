.text
.macro selector name, mode
.section .text.\name,"ax",@progbits
.p2align 4
.globl \name
.type \name,@function
\name:
    mov rdi, [rsp+8]
    movzx esi, word ptr [rsp+16]
    mov rdx, [rsp+24]
    movzx ecx, word ptr [rsp+32]
    mov r8d, \mode
    sub rsp, 8
    call {route}
    cmp eax, 1
    je .Lx\@
    cmp eax, 2
    je .Ly\@
.if \mode == 2
    fld tbyte ptr [rsp+32]
    fld tbyte ptr [rsp+16]
    fcomi st(0), st(1)
    jbe .Lzero\@
    fsubrp st(1), st(0)
    jmp .Lspill\@
.Lzero\@:
    fstp st(0)
    fstp st(0)
    fldz
    jmp .Lspill\@
.else
    fld tbyte ptr [rsp+16]
    fld tbyte ptr [rsp+32]
    fcomi st(0), st(1)
.if \mode == 1
    fcmovbe st(0), st(1)
.else
    fcmovnbe st(0), st(1)
.endif
    fstp st(1)
    jmp .Lret\@
.endif
.Ly\@:
    fld tbyte ptr [rsp+32]
.if \mode == 2
.Lspill\@:
    fstp tbyte ptr [rsp+16]
.else
    jmp .Lret\@
.endif
.Lx\@:
    fld tbyte ptr [rsp+16]
.Lret\@:
    add rsp, 8
    ret
.size \name,.-\name
.endm
selector fmaxl,1
selector fminl,0
selector fdiml,2
.section .note.GNU-stack,"",@progbits
