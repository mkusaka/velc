/* TLS descriptor resolvers. x0 holds the descriptor and returns the offset
 * from TP; every other register, including NZCV, belongs to the caller. */
.text
.p2align 4
.globl __velc_tlsdesc_static
.hidden __velc_tlsdesc_static
.type __velc_tlsdesc_static,%function
__velc_tlsdesc_static:
    ldr x0, [x0, #8]
    ret
.size __velc_tlsdesc_static, .-__velc_tlsdesc_static

.p2align 4
.globl __velc_tlsdesc_dynamic
.hidden __velc_tlsdesc_dynamic
.type __velc_tlsdesc_dynamic,%function
__velc_tlsdesc_dynamic:
    stp x1, x2, [sp, #-32]!
    str x3, [sp, #16]
    ldr x1, [x0, #8]
    ldr x2, [x1]
    mrs x3, tpidr_el0
    cbz x2, 1f
    ldr x0, [x3, x2]
    cbz x0, 1f
    ldr x2, [x1, #16]
    add x0, x0, x2
    sub x0, x0, x3
    ldr x3, [sp, #16]
    ldp x1, x2, [sp], #32
    ret
    /* First use in this thread: create the image through the runtime. */
1:  sub sp, sp, #656
    stp x4, x5, [sp]
    stp x6, x7, [sp, #16]
    stp x8, x9, [sp, #32]
    stp x10, x11, [sp, #48]
    stp x12, x13, [sp, #64]
    stp x14, x15, [sp, #80]
    stp x16, x17, [sp, #96]
    stp x18, x3, [sp, #112]
    stp x29, x30, [sp, #128]
    stp q0, q1, [sp, #144]
    stp q2, q3, [sp, #176]
    stp q4, q5, [sp, #208]
    stp q6, q7, [sp, #240]
    stp q8, q9, [sp, #272]
    stp q10, q11, [sp, #304]
    stp q12, q13, [sp, #336]
    stp q14, q15, [sp, #368]
    stp q16, q17, [sp, #400]
    stp q18, q19, [sp, #432]
    stp q20, q21, [sp, #464]
    stp q22, q23, [sp, #496]
    stp q24, q25, [sp, #528]
    stp q26, q27, [sp, #560]
    stp q28, q29, [sp, #592]
    stp q30, q31, [sp, #624]
    mrs x2, nzcv
    str x2, [sp, #680]
    mov x0, x1
    bl __velc_tlsdesc_create
    ldr x2, [sp, #680]
    msr nzcv, x2
    ldp q30, q31, [sp, #624]
    ldp q28, q29, [sp, #592]
    ldp q26, q27, [sp, #560]
    ldp q24, q25, [sp, #528]
    ldp q22, q23, [sp, #496]
    ldp q20, q21, [sp, #464]
    ldp q18, q19, [sp, #432]
    ldp q16, q17, [sp, #400]
    ldp q14, q15, [sp, #368]
    ldp q12, q13, [sp, #336]
    ldp q10, q11, [sp, #304]
    ldp q8, q9, [sp, #272]
    ldp q6, q7, [sp, #240]
    ldp q4, q5, [sp, #208]
    ldp q2, q3, [sp, #176]
    ldp q0, q1, [sp, #144]
    ldp x29, x30, [sp, #128]
    ldp x18, x3, [sp, #112]
    ldp x16, x17, [sp, #96]
    ldp x14, x15, [sp, #80]
    ldp x12, x13, [sp, #64]
    ldp x10, x11, [sp, #48]
    ldp x8, x9, [sp, #32]
    ldp x6, x7, [sp, #16]
    ldp x4, x5, [sp]
    add sp, sp, #656
    sub x0, x0, x3
    ldr x3, [sp, #16]
    ldp x1, x2, [sp], #32
    ret
.hidden __velc_tlsdesc_create
.size __velc_tlsdesc_dynamic, .-__velc_tlsdesc_dynamic
