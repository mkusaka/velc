/* Entry of the interpreter, both as PT_INTERP and when run as a command. */
.text
.p2align 4
.globl _dlstart
.type _dlstart,@function
.hidden __ehdr_start
.hidden _DYNAMIC
.hidden __velc_ld_relative, __velc_ld_symbols, __velc_ld_run
_dlstart:
    xor ebp, ebp
    mov r12, rsp
    and rsp, -16
    lea r13, [rip + __ehdr_start]
    lea r14, [rip + _DYNAMIC]
    /* Separate calls keep address loads behind the relocations they need. */
    mov rdi, r13
    mov rsi, r14
    call __velc_ld_relative
    mov rdi, r12
    mov rsi, r13
    mov rdx, r14
    call __velc_ld_symbols
    mov rdi, r12
    call __velc_ld_run
    /* rax: program entry, rdx: its initial stack pointer. In the program rdx
     * would be a function to call at the end. */
    mov rsp, rdx
    xor edx, edx
    xor ebp, ebp
    jmp rax
.size _dlstart, .-_dlstart

/* Internal names of the static archive. Like musl's, they are not exported. */
.hidden __fmodeflags, __mo_lookup, __month_to_secs, __year_to_secs, __unmapself
.hidden __gettextdomain, __crypt_md5, __crypt_sha256, __crypt_sha512

/* Callbacks come from PT_DYNAMIC of each object, never from these bounds. */
.section .rodata,"a",@progbits
.p2align 3
.globl __init_array_start,__init_array_end,__fini_array_start,__fini_array_end
.hidden __init_array_start,__init_array_end,__fini_array_start,__fini_array_end
__init_array_start:
__init_array_end:
__fini_array_start:
__fini_array_end:
.section .note.GNU-stack,"",@progbits
