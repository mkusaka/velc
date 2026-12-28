#ifdef __aarch64__
/* The jmp_buf is at sp, and sp itself behind it. */
.text
.globl check_registers
.type check_registers,%function
check_registers:
    stp x29, x30, [sp, #-160]!
    stp x19, x20, [sp, #16]
    stp x21, x22, [sp, #32]
    stp x23, x24, [sp, #48]
    stp x25, x26, [sp, #64]
    stp x27, x28, [sp, #80]
    stp d8, d9, [sp, #96]
    stp d10, d11, [sp, #112]
    stp d12, d13, [sp, #128]
    stp d14, d15, [sp, #144]
    sub sp, sp, #336
.irp n, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29
    mov x\n, #\n
.endr
.irp n, 8, 9, 10, 11, 12, 13, 14, 15
    mov x1, #(\n + 100)
    fmov d\n, x1
.endr
    mov x0, sp
    str x0, [x0, #320]
    bl setjmp
    cbnz w0, 1f
.irp n, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29
    mov x\n, #0
.endr
.irp n, 8, 9, 10, 11, 12, 13, 14, 15
    fmov d\n, xzr
.endr
    mov x0, sp
    mov w1, #17
    sub sp, sp, #64
    bl longjmp
    brk #1
1:  cmp w0, #17
    b.ne 2f
    mov x1, sp
    ldr x2, [x1, #320]
    cmp x1, x2
    b.ne 2f
.irp n, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29
    cmp x\n, #\n
    b.ne 2f
.endr
.irp n, 8, 9, 10, 11, 12, 13, 14, 15
    fmov x1, d\n
    cmp x1, #(\n + 100)
    b.ne 2f
.endr
    mov w0, #1
    b 3f
2:  mov w0, #0
3:  add sp, sp, #336
    ldp x19, x20, [sp, #16]
    ldp x21, x22, [sp, #32]
    ldp x23, x24, [sp, #48]
    ldp x25, x26, [sp, #64]
    ldp x27, x28, [sp, #80]
    ldp d8, d9, [sp, #96]
    ldp d10, d11, [sp, #112]
    ldp d12, d13, [sp, #128]
    ldp d14, d15, [sp, #144]
    ldp x29, x30, [sp], #160
    ret
.section .note.GNU-stack,"",%progbits
#else
.text
.globl check_registers
.type check_registers,@function
check_registers:
    pushq %rbp
    pushq %rbx
    pushq %r12
    pushq %r13
    pushq %r14
    pushq %r15
    subq $216,%rsp
    movq $11,%rbx
    movq $22,%rbp
    movq $33,%r12
    movq $44,%r13
    movq $55,%r14
    movq $66,%r15
    movq %rsp,%rdi
    movq %rsp,200(%rdi)
    call setjmp
    testl %eax,%eax
    jnz .Lcheck
    movq %rsp,%rdi
    movl $17,%esi
    xorq %rbx,%rbx
    xorq %rbp,%rbp
    xorq %r12,%r12
    xorq %r13,%r13
    xorq %r14,%r14
    xorq %r15,%r15
    subq $64,%rsp
    call longjmp
    ud2
.Lcheck:
    cmpl $17,%eax
    jne .Lbad
    cmpq %rsp,200(%rsp)
    jne .Lbad
    cmpq $11,%rbx
    jne .Lbad
    cmpq $22,%rbp
    jne .Lbad
    cmpq $33,%r12
    jne .Lbad
    cmpq $44,%r13
    jne .Lbad
    cmpq $55,%r14
    jne .Lbad
    cmpq $66,%r15
    jne .Lbad
    movl $1,%eax
    jmp .Ldone
.Lbad:
    xorl %eax,%eax
.Ldone:
    addq $216,%rsp
    popq %r15
    popq %r14
    popq %r13
    popq %r12
    popq %rbx
    popq %rbp
    ret
.section .note.GNU-stack,"",@progbits
#endif
