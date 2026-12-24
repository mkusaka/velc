# __velc_cp_gate(pending, nr, a, b, c, d, e, f)
# The handler redirects a program counter in [begin, end) to __velc_cp_cancel,
# so the check and the syscall are one step as far as a request is concerned.
# From the instruction after the syscall onwards the result must be kept.
.text
.p2align 4
.hidden __velc_cp_gate, __velc_cp_begin, __velc_cp_end, __velc_cp_cancel
.globl __velc_cp_gate, __velc_cp_begin, __velc_cp_end, __velc_cp_cancel
.type __velc_cp_gate,@function
__velc_cp_gate:
__velc_cp_begin:
    mov eax, dword ptr [rdi]
    test eax, eax
    jnz __velc_cp_cancel
    mov rax, rsi
    mov rdi, rdx
    mov rsi, rcx
    mov rdx, r8
    mov r10, r9
    mov r8, qword ptr [rsp + 8]
    mov r9, qword ptr [rsp + 16]
    syscall
__velc_cp_end:
    ret
__velc_cp_cancel:
    jmp __velc_cancel
.size __velc_cp_gate,.-__velc_cp_gate
