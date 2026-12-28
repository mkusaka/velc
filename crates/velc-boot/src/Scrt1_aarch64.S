.text
.p2align 4
.globl _start
.type _start,%function
.weak _init
.weak _fini
_start:
    mov x29, #0
    mov x30, #0
    mov x9, sp
    and sp, x9, #-16
    ldr x1, [x9]
    add x2, x9, #8
    adrp x0, main
    add x0, x0, :lo12:main
    adrp x3, :got:_init
    ldr x3, [x3, :got_lo12:_init]
    adrp x4, :got:_fini
    ldr x4, [x4, :got_lo12:_fini]
    mov x5, #0
    adrp x16, :got:__libc_start_main
    ldr x16, [x16, :got_lo12:__libc_start_main]
    blr x16
    udf #0
.size _start, .-_start
.section .data.rel.ro.local,"aw",%progbits
.p2align 3
.weak __dso_handle
.hidden __dso_handle
.type __dso_handle,%object
__dso_handle:
    .xword __dso_handle
.size __dso_handle, .-__dso_handle
.section .note.GNU-stack,"",%progbits
