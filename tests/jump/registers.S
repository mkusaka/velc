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
