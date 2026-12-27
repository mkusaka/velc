// Native binary80 C99 layout and arithmetic for pinned clogl.
// Outgoing SysV binary80 objects at rsp+0 and rsp+16; the caller's
// originals at rsp+80/+96 remain unchanged for both calls.
.section .text.clogl,"ax",@progbits
.p2align 4
.globl clogl
.type clogl,@function
clogl:
    sub rsp,64+8
    .macro args80
    mov rax,qword ptr [rsp+80]
    mov qword ptr [rsp],rax
    mov rax,qword ptr [rsp+88]
    mov qword ptr [rsp+8],rax
    mov rax,qword ptr [rsp+96]
    mov qword ptr [rsp+16],rax
    mov rax,qword ptr [rsp+104]
    mov qword ptr [rsp+24],rax
    .endm
    args80
    call cabsl
    fstp tbyte ptr [rsp+32]
    args80
    call cargl
    fstp tbyte ptr [rsp+48]
    fld tbyte ptr [rsp+32]
    fstp tbyte ptr [rsp]
    call logl
    fld tbyte ptr [rsp+48]
    fxch st(1)
    add rsp,72
    ret
.size clogl,.-clogl
.section .note.GNU-stack,"",@progbits
