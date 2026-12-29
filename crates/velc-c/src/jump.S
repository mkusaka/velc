/* Linux x86_64 SysV; no C stack frames survive across a nonlocal jump. */
.text
.macro export n
.globl \n
.type \n,@function
.endm
.macro capture_gprs
    movq %r15, 40(%rdi)
    movq %r14, 32(%rdi)
    movq %r13, 24(%rdi)
    movq %r12, 16(%rdi)
    movq %rbp, 8(%rdi)
    movq %rbx, (%rdi)
    leaq 8(%rsp), %rcx
    movq %rcx, 48(%rdi)
.endm
.section .text.setjmp,"ax",@progbits
.p2align 4
export setjmp
export _setjmp
export __setjmp
setjmp:
_setjmp:
__setjmp:
.Lsetjmp:
    capture_gprs
    movq (%rsp), %rax
    movq %rax, 56(%rdi)
    subl %eax, %eax
    ret

.section .text.__velc_jump_resume,"ax",@progbits
.p2align 4
export _longjmp
.set _longjmp, longjmp
export __velc_jump_resume
.hidden __velc_jump_resume
__velc_jump_resume:
    movq 56(%rdi), %r10
    movl %esi, %eax
    movq 40(%rdi), %r15
    movq 32(%rdi), %r14
    movq 24(%rdi), %r13
    movq 16(%rdi), %r12
    movq 8(%rdi), %rbp
    movq (%rdi), %rbx
    movq 48(%rdi), %rsp
    jmp *%r10

.section .text.siglongjmp,"ax",@progbits
export siglongjmp
siglongjmp:
    jmp longjmp
.size siglongjmp, .-siglongjmp

.section .text.sigsetjmp,"ax",@progbits
.p2align 4
export sigsetjmp
export __sigsetjmp
sigsetjmp:
__sigsetjmp:
    testl %esi,%esi
    jz .Lsetjmp
    capture_gprs
    movq (%rsp), %rcx
    movq %rcx, 64(%rdi)    /* continuation return PC */
    movq %rbx, 80(%rdi)    /* original caller RBX */
    movq %rdi, (%rdi)      /* restore the context pointer as RBX */
    leaq .Lmask_resume(%rip), %rcx
    movq %rcx, 56(%rdi)
    xorl %esi,%esi
    jmp __sigsetjmp_tail

.Lmask_resume:             /* restored RSP is the caller's pre-call RSP */
    movq 64(%rbx), %r10
    movq %rbx,%rdi
    movl %eax,%esi
    movq 80(%rbx),%rbx
    pushq %r10             /* tail helper returns into the original caller */
    jmp __sigsetjmp_tail

.hidden __sigsetjmp_tail
.section .note.GNU-stack,"",@progbits
