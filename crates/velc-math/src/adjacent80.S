.section .text.nextafterl,"ax",@progbits
.hidden __velc_adjacent80_nan, __velc_adjacent80_plan
.globl nextafterl
.type nextafterl,@function
nextafterl:
.cfi_startproc
    sub rsp, 40
.cfi_adjust_cfa_offset 40
    // Original stack args [rsp+48] and [rsp+64] are now 16-byte slots.
    mov rdi,[rsp+48]
    movzx esi,word ptr [rsp+56]
    mov rdx,[rsp+64]
    movzx ecx,word ptr [rsp+72]
    call __velc_adjacent80_nan
    test eax,eax
    jnz .Ladj80_nan
    fld tbyte ptr [rsp+64]
    fld tbyte ptr [rsp+48]
    fucomip st(0),st(1)
    jp .Ladj80_neq
    je .Ladj80_ret
.Ladj80_neq:
    setb cl
    fstp st(0)
    // NaNs were excluded. The first ordered compare already loads both
    // operands natively, so repeating it cannot add new sticky status.
    // Retain the x87 snapshot to preserve the reference's raw pseudo-input path.
    fld tbyte ptr [rsp+48]
    fstp tbyte ptr [rsp]
    mov rdi,[rsp+48]
    movzx esi,word ptr [rsp+56]
    movzx edx,word ptr [rsp+72]
    movzx ecx,cl
    movzx r8d,word ptr [rsp+8]
    call __velc_adjacent80_plan
    mov [rsp],rax
    mov word ptr [rsp+8],dx
    shr edx,16
    cmp edx,2
    je .Ladj80_over
    fld tbyte ptr [rsp]
    test edx,edx
    jz .Ladj80_ret
    // x*x + result*result, with the returned result remaining in ST0.
    fld tbyte ptr [rsp+48]
    fmul st(0),st(0)
    fld st(1)
    fmul st(0),st(2)
    faddp st(1),st(0)
    fstp tbyte ptr [rsp+16]
    jmp .Ladj80_ret
.Ladj80_over:
    fld tbyte ptr [rsp+48]
    fadd st(0),st(0)
    jmp .Ladj80_ret
.Ladj80_nan:
    fld tbyte ptr [rsp+48]
    fld tbyte ptr [rsp+64]
    faddp st(1),st(0)
.Ladj80_ret:
    add rsp,40
.cfi_adjust_cfa_offset -40
    ret
.cfi_endproc
.size nextafterl,.-nextafterl

.section .text.nexttowardl,"ax",@progbits
.globl nexttowardl
.type nexttowardl,@function
nexttowardl:
.cfi_startproc
    jmp nextafterl
.cfi_endproc
.size nexttowardl,.-nexttowardl
.section .note.GNU-stack,"",@progbits
