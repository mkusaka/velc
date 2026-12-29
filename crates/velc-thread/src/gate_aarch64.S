// __velc_cp_gate(pending, nr, a, b, c, d, e, f)
// The handler redirects a program counter in [begin, end) to __velc_cp_cancel,
// so the check and the syscall are one step as far as a request is concerned.
// From the instruction after the syscall onwards the result must be kept.
.text
.p2align 4
.hidden __velc_cp_gate, __velc_cp_begin, __velc_cp_end, __velc_cp_cancel
.globl __velc_cp_gate, __velc_cp_begin, __velc_cp_end, __velc_cp_cancel
.type __velc_cp_gate,%function
__velc_cp_gate:
__velc_cp_begin:
    ldr w0, [x0]
    cbnz w0, __velc_cp_cancel
    mov x8, x1
    mov x0, x2
    mov x1, x3
    mov x2, x4
    mov x3, x5
    mov x4, x6
    mov x5, x7
    svc 0
__velc_cp_end:
    ret
__velc_cp_cancel:
    b __velc_cancel
.size __velc_cp_gate,.-__velc_cp_gate
