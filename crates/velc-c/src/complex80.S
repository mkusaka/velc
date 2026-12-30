.section .rodata.cprojl,"a",@progbits
.p2align 2
.Lcxinf: .long 0x7f800000
.section .text.creall,"ax",@progbits
.globl creall
.type creall,@function
creall:
    fld tbyte ptr [rsp+8]
    ret
.size creall,.-creall
.section .text.cimagl,"ax",@progbits
.globl cimagl
.type cimagl,@function
cimagl:
    fld tbyte ptr [rsp+24]
    ret
.size cimagl,.-cimagl
.section .text.conjl,"ax",@progbits
.globl conjl
.type conjl,@function
conjl:
    fld tbyte ptr [rsp+24]
    fchs
    fld tbyte ptr [rsp+8]
    ret
.size conjl,.-conjl
.section .text.cprojl,"ax",@progbits
.globl cprojl
.type cprojl,@function
cprojl:
.cfi_startproc
    sub rsp,8
.cfi_adjust_cfa_offset 8
    mov rdi,[rsp+16]
    movzx esi,word ptr [rsp+24]
    mov rdx,[rsp+32]
    movzx ecx,word ptr [rsp+40]
    call {project}
    test ax,ax
    jne .Lcxproject
    fld tbyte ptr [rsp+16]
    fld tbyte ptr [rsp+32]
    fxch st(1)
    jmp .Lcxret
.Lcxproject:
    fldz
    test ax,0x8000
    jz .Lcxpos
    fchs
.Lcxpos:
    fld dword ptr [rip+.Lcxinf]
.Lcxret:
    add rsp,8
.cfi_adjust_cfa_offset -8
    ret
.cfi_endproc
.size cprojl,.-cprojl
.section .note.GNU-stack,"",@progbits
