.text
.p2align 4
.globl _start
.type _start,@function
.weak _init
.weak _fini
_start:
    xor %ebp, %ebp
    xor %r9d, %r9d
    mov _fini@GOTPCREL(%rip), %r8
    mov _init@GOTPCREL(%rip), %rcx
    mov (%rsp), %esi
    lea 8(%rsp), %rdx
    lea main(%rip), %rdi
    and $-16, %rsp
    call *__libc_start_main@GOTPCREL(%rip)
    ud2
.size _start, .-_start
.section .data.rel.ro.local,"aw",@progbits
.p2align 3
.weak __dso_handle
.hidden __dso_handle
.type __dso_handle,@object
__dso_handle:
    .quad __dso_handle
.size __dso_handle, .-__dso_handle
.section .note.GNU-stack,"",@progbits
