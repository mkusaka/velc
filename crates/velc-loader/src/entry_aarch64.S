/* Entry of the owned AArch64 interpreter. */
.text
.p2align 4
.globl _dlstart
.type _dlstart,%function
.hidden __ehdr_start
.hidden __velc_relocate_interp
.hidden __velc_prepare_program
_dlstart:
    mov x29, #0
    mov x30, #0
    mov x19, sp
    and sp, x19, #-16
    adrp x0, __ehdr_start
    add x0, x0, :lo12:__ehdr_start
    bl __velc_relocate_interp
    tbz w0, #0, .Lreject
    mov x0, x19
    adrp x1, __ehdr_start
    add x1, x1, :lo12:__ehdr_start
    bl __velc_prepare_program
    cbz x0, .Lreject
    mov x16, x0
    mov sp, x19
    mov x0, #0
    mov x29, #0
    mov x30, #0
    br x16
.Lreject:
    mov x0, #127
    mov x8, #94
    svc #0
    udf #0
.size _dlstart, .-_dlstart

/* The interpreter has no constructors of its own. Application callbacks
 * come from its relocated PT_DYNAMIC, not the interpreter's empty arrays. */
.section .rodata,"a",%progbits
.p2align 3
.globl __init_array_start,__init_array_end,__fini_array_start,__fini_array_end
.hidden __init_array_start,__init_array_end,__fini_array_start,__fini_array_end
__init_array_start:
__init_array_end:
__fini_array_start:
__fini_array_end:
.section .note.GNU-stack,"",%progbits

/* Match musl's static-global but interpreter-private helpers. */
.hidden __fmodeflags
.hidden __month_to_secs,__year_to_secs
.hidden __mo_lookup
.hidden __gettextdomain
.hidden __unmapself
.hidden __crypt_md5,__crypt_sha256,__crypt_sha512
