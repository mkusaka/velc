.text
.globl _start
.type _start,%function
_start:
    mov x29, #0
    mov x30, #0
#ifdef VELC_STATIC_PIE
    /* No stack consumers or GOT access before self-relocation. */
    .hidden __velc_relocate
    .hidden __velc_start_pie
    .hidden __ehdr_start
    mov x19, sp
    and sp, x19, #-16
    adrp x0, __ehdr_start
    add x0, x0, :lo12:__ehdr_start
    bl __velc_relocate
    tst w0, #0xff
    b.eq .Lreject
    mov x0, x19
    adrp x1, __ehdr_start
    add x1, x1, :lo12:__ehdr_start
    adrp x2, main
    add x2, x2, :lo12:main
    bl __velc_start_pie
.Lreject:
    mov x0, #127
    mov x8, #94
    svc 0
#else
    mov x0, sp
    and sp, x0, #-16
    adrp x1, main
    add x1, x1, :lo12:main
    bl __velc_start
#endif
    brk #1
.size _start, .-_start

.macro optional name, target
.weak \target
.globl \name
.hidden \name
.type \name,%function
\name:
    adrp x16, :got:\target
    ldr x16, [x16, :got_lo12:\target]
    cbz x16, 1f
    br x16
1:  ret
.size \name, .-\name
.endm
optional __velc_init_optional, _init
optional __velc_fini_optional, _fini

.section .data.rel.ro.local,"aw",%progbits
.p2align 3
.weak __dso_handle
.hidden __dso_handle
.type __dso_handle,%object
__dso_handle:
    .xword __dso_handle
.size __dso_handle, .-__dso_handle

.section .note.GNU-stack,"",%progbits
