/* Entry of the interpreter, both as PT_INTERP and when run as a command. */
.text
.p2align 4
.globl _dlstart
.type _dlstart,%function
.hidden __ehdr_start
.hidden _DYNAMIC
.hidden __velc_ld_relative, __velc_ld_symbols, __velc_ld_run
_dlstart:
    mov x29, #0
    mov x30, #0
    mov x19, sp
    and sp, x19, #-16
    adrp x20, __ehdr_start
    add x20, x20, :lo12:__ehdr_start
    adrp x21, _DYNAMIC
    add x21, x21, :lo12:_DYNAMIC
    /* Separate calls keep address loads behind the relocations they need. */
    mov x0, x20
    mov x1, x21
    bl __velc_ld_relative
    mov x0, x19
    mov x1, x20
    mov x2, x21
    bl __velc_ld_symbols
    mov x0, x19
    bl __velc_ld_run
    /* x0: program entry, x1: its initial stack pointer. */
    mov x16, x0
    mov sp, x1
    mov x0, #0
    mov x29, #0
    mov x30, #0
    br x16
.size _dlstart, .-_dlstart

/* Internal names of the static archive. Like musl's, they are not exported. */
.hidden __fmodeflags, __mo_lookup, __month_to_secs, __year_to_secs, __unmapself

/* Callbacks come from PT_DYNAMIC of each object, never from these bounds. */
.section .rodata,"a",%progbits
.p2align 3
.globl __init_array_start,__init_array_end,__fini_array_start,__fini_array_end
.hidden __init_array_start,__init_array_end,__fini_array_start,__fini_array_end
__init_array_start:
__init_array_end:
__fini_array_start:
__fini_array_end:
.section .note.GNU-stack,"",%progbits
