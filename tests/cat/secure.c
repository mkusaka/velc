/* The entry of a program that the kernel started as privileged: AT_SECURE in the vector on the first stack is one
   before the library reads it. Without such an entry nothing changes, and the program fails. */
__asm__(".text\n"
        ".globl secure_start\n"
        "secure_start:\n"
        "	mov (%rsp), %rax\n"
        "	lea 16(%rsp,%rax,8), %rcx\n"
        "1:	add $8, %rcx\n"
        "	cmpq $0, -8(%rcx)\n"
        "	jne 1b\n"
        "2:	mov (%rcx), %rax\n"
        "	test %rax, %rax\n"
        "	je 4f\n"
        "	cmp $23, %rax\n"
        "	jne 3f\n"
        "	movq $1, 8(%rcx)\n"
        "3:	add $16, %rcx\n"
        "	jmp 2b\n"
        "4:	jmp _start\n");
