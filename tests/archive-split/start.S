/* Exit with what the function START returns. */
.text
.globl _start
_start:
#ifdef __x86_64__
    call START
    movl %eax, %edi
    movl $60, %eax
    syscall
#else
    bl START
    mov x8, 93
    svc 0
#endif
.section .note.GNU-stack, "", %progbits
