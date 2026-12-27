/* A unit whose function reaches a private function of another member through the
   global offset table, and one in the middle of a section. */
#ifdef __x86_64__
#define RETURN(n) movl $n, %eax; ret
#define GO(f) movq f@GOTPCREL(%rip), %rax; jmp *%rax
#else
#define RETURN(n) mov w0, n; ret
#define GO(f) adrp x0, :got:f; ldr x0, [x0, :got_lo12:f]; br x0
#endif
.section .text.first, "ax", %progbits
.globl first
first: RETURN(1)
.balign 16
middle: RETURN(2)
.balign 16
last: RETURN(3)
.section .text.second, "ax", %progbits
.globl second
second: GO(middle)
.section .text.third, "ax", %progbits
.globl third
third: GO(last)
.section .note.GNU-stack, "", %progbits
