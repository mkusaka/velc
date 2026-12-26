/* TLS descriptor resolvers. rax holds the descriptor and returns the offset
 * from TP; every other register but the flags belongs to the caller. */
.text
.p2align 4
.globl __velc_tlsdesc_static
.hidden __velc_tlsdesc_static
.type __velc_tlsdesc_static,@function
__velc_tlsdesc_static:
    mov rax, [rax + 8]
    ret
.size __velc_tlsdesc_static, .-__velc_tlsdesc_static

.p2align 4
.globl __velc_tlsdesc_dynamic
.hidden __velc_tlsdesc_dynamic
.type __velc_tlsdesc_dynamic,@function
__velc_tlsdesc_dynamic:
    mov rax, [rax + 8]
    push rdx
    mov rdx, [rax]
    test rdx, rdx
    jz 1f
    mov rdx, fs:[rdx]
    test rdx, rdx
    jz 1f
    add rdx, [rax + 16]
    mov rax, rdx
    sub rax, fs:[0]
    pop rdx
    ret
    /* First use in this thread: create the image through the runtime. It has
     * only SSE2 code, and calls nothing outside of itself, so the upper parts
     * of wider registers stay as they are. */
1:  push rbp
    mov rbp, rsp
    push rcx
    push rsi
    push rdi
    push r8
    push r9
    push r10
    push r11
    sub rsp, 256
    and rsp, -16
    movaps [rsp], xmm0
    movaps [rsp + 16], xmm1
    movaps [rsp + 32], xmm2
    movaps [rsp + 48], xmm3
    movaps [rsp + 64], xmm4
    movaps [rsp + 80], xmm5
    movaps [rsp + 96], xmm6
    movaps [rsp + 112], xmm7
    movaps [rsp + 128], xmm8
    movaps [rsp + 144], xmm9
    movaps [rsp + 160], xmm10
    movaps [rsp + 176], xmm11
    movaps [rsp + 192], xmm12
    movaps [rsp + 208], xmm13
    movaps [rsp + 224], xmm14
    movaps [rsp + 240], xmm15
    mov rdi, rax
    call __velc_tlsdesc_create
    movaps xmm0, [rsp]
    movaps xmm1, [rsp + 16]
    movaps xmm2, [rsp + 32]
    movaps xmm3, [rsp + 48]
    movaps xmm4, [rsp + 64]
    movaps xmm5, [rsp + 80]
    movaps xmm6, [rsp + 96]
    movaps xmm7, [rsp + 112]
    movaps xmm8, [rsp + 128]
    movaps xmm9, [rsp + 144]
    movaps xmm10, [rsp + 160]
    movaps xmm11, [rsp + 176]
    movaps xmm12, [rsp + 192]
    movaps xmm13, [rsp + 208]
    movaps xmm14, [rsp + 224]
    movaps xmm15, [rsp + 240]
    mov rcx, [rbp - 8]
    mov rsi, [rbp - 16]
    mov rdi, [rbp - 24]
    mov r8, [rbp - 32]
    mov r9, [rbp - 40]
    mov r10, [rbp - 48]
    mov r11, [rbp - 56]
    sub rax, fs:[0]
    mov rsp, rbp
    pop rbp
    pop rdx
    ret
.hidden __velc_tlsdesc_create
.size __velc_tlsdesc_dynamic, .-__velc_tlsdesc_dynamic
