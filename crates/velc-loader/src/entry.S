.text
.p2align 4
.globl _dlstart
.type _dlstart,@function
.hidden __ehdr_start
.hidden __velc_relocate_interp
.hidden __velc_prepare_program
_dlstart:
    xor %ebp, %ebp
    mov %rsp, %r12
    and $-16, %rsp
    lea __ehdr_start(%rip), %rdi
    call __velc_relocate_interp
    test %al, %al
    jz .Lreject
    mov %r12, %rdi
    lea __ehdr_start(%rip), %rsi
    call __velc_prepare_program
    test %rax, %rax
    jz .Lreject
    mov %r12, %rsp
    xor %edx, %edx
    jmp *%rax
.Lreject:
    mov $127, %edi
    mov $231, %eax
    syscall
    ud2
.size _dlstart, .-_dlstart

/* The interpreter has no constructors of its own. Application callbacks
 * come from its relocated PT_DYNAMIC, not the interpreter's empty arrays. */
.section .rodata,"a",@progbits
.p2align 3
.globl __init_array_start,__init_array_end,__fini_array_start,__fini_array_end
.hidden __init_array_start,__init_array_end,__fini_array_start,__fini_array_end
__init_array_start:
__init_array_end:
__fini_array_start:
__fini_array_end:
.section .note.GNU-stack,"",@progbits

/* Match musl's static-global but interpreter-private helper. */
.globl __fmodeflags
.hidden __fmodeflags

/* Static-global legacy civil helpers, local in the owned interpreter. */
.hidden __month_to_secs,__year_to_secs
.hidden __mo_lookup
.hidden __gettextdomain

/* Static-global retirement leaf, private to the owned interpreter. */
.hidden __unmapself
.hidden __crypt_md5,__crypt_sha256,__crypt_sha512
