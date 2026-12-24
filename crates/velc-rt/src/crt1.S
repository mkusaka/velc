.text
.globl _start
.type _start,@function
_start:
    xor %ebp, %ebp
#ifdef VELC_STATIC_PIE
    /* No stack consumers or GOT access before self-relocation. */
    .hidden __velc_relocate
    .hidden __velc_start_pie
    .hidden __ehdr_start
    mov %rsp, %r12
    and $-16, %rsp
    lea __ehdr_start(%rip), %rdi
    call __velc_relocate
    test %al, %al
    jz .Lreject
    mov %r12, %rdi
    lea __ehdr_start(%rip), %rsi
    lea main(%rip), %rdx
    call __velc_start_pie
.Lreject:
    mov $127, %edi
    mov $231, %eax
    syscall
#else
    mov %rsp, %rdi
    and $-16, %rsp
    lea main(%rip), %rsi
    call __velc_start
#endif
    ud2
.size _start, .-_start

.weak _init
.weak _fini
.globl __velc_init_optional
.hidden __velc_init_optional
.type __velc_init_optional,@function
__velc_init_optional:
    mov _init@GOTPCREL(%rip), %rax
    test %rax, %rax
    jz 1f
    jmp *%rax
1:  ret
.size __velc_init_optional, .-__velc_init_optional

.globl __velc_fini_optional
.hidden __velc_fini_optional
.type __velc_fini_optional,@function
__velc_fini_optional:
    mov _fini@GOTPCREL(%rip), %rax
    test %rax, %rax
    jz 1f
    jmp *%rax
1:  ret
.size __velc_fini_optional, .-__velc_fini_optional

.section .data.rel.ro.local,"aw",@progbits
.p2align 3
.weak __dso_handle
.hidden __dso_handle
.type __dso_handle,@object
__dso_handle:
    .quad __dso_handle
.size __dso_handle, .-__dso_handle

.section .note.GNU-stack,"",@progbits
