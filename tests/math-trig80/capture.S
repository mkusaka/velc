.intel_syntax noprefix
.text
.globl captured
.type captured,@function
captured:
    push rbx
    mov rbx,rdi
    sub rsp,16
    mov rax,qword ptr [rsp+32]
    mov qword ptr [rsp],rax
    mov rax,qword ptr [rsp+40]
    mov qword ptr [rsp+8],rax
    call rsi
    fnstsw word ptr [rbx]
    add rsp,16
    pop rbx
    ret
.size captured,.-captured
.section .note.GNU-stack,"",@progbits
