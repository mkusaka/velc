// Pinned FreeBSD/Sun cube root port: retain SSE2 seed refinements and the
// distinct x87 final refinement. The two local Rust tails do only integers.
.section .text.cbrtl,"ax",@progbits
.p2align 4
.globl cbrtl
.type cbrtl,@function
cbrtl:
    sub rsp, 88
    fld tbyte ptr [rsp+96]
    fld st(0)
    fstp tbyte ptr [rsp+32]
    movzx eax, word ptr [rsp+104]
    mov ecx, eax
    and ecx, 0x8000
    mov dword ptr [rsp+64], ecx
    and eax, 0x7fff
    cmp eax, 0x7fff
    je .Lexception
    fstp st(0)
    test eax, eax
    jnz .Lreduced
    fld tbyte ptr [rsp+96]
    fmul dword ptr [rip+.Lpow120]
    fstp tbyte ptr [rsp+32]
    movzx eax, word ptr [rsp+40]
    and eax, 0x7fff
    jnz .Lsubnormal
    fld tbyte ptr [rsp+96]
    jmp .Lreturn
.Lsubnormal:
    sub eax, 120
.Lreduced:
    lea edi, [eax-16383]
    call {cube_plan}
    mov ecx, eax
    shr eax, 16
    or cx, word ptr [rsp+64]
    mov word ptr [rsp+40], 0x3fff
    fld tbyte ptr [rsp+32]
    cmp eax, 1
    je .Ltimes2
    cmp eax, 2
    jne .Lscale
    fmul dword ptr [rip+.Lfour]
    jmp .Lscale
.Ltimes2:
    fadd st(0), st(0)
.Lscale:
    fld1
    fstp tbyte ptr [rsp+48]
    mov word ptr [rsp+56], cx
    fst qword ptr [rsp+16]
    fst dword ptr [rsp+24]
    mov edi, dword ptr [rsp+24]
    call {cube_seed}

    // The integer helper has no x87 or SIMD instructions. Seed conversion
    // and two 53-bit iterations use the active MXCSR rounding control.
    movsd xmm1, qword ptr [rsp+16]
    movd xmm0, eax
    cvtss2sd xmm0, xmm0
    movapd xmm3, xmm1
    addsd xmm3, xmm1
    movapd xmm2, xmm3
    movapd xmm4, xmm0
    mulsd xmm4, xmm0
    mulsd xmm4, xmm0
    addsd xmm2, xmm4
    mulsd xmm0, xmm2
    movapd xmm2, xmm1
    addsd xmm2, xmm4
    addsd xmm2, xmm4
    divsd xmm0, xmm2
    movapd xmm2, xmm0
    mulsd xmm2, xmm0
    mulsd xmm2, xmm0
    addsd xmm3, xmm2
    addsd xmm1, xmm2
    mulsd xmm3, xmm0
    addsd xmm1, xmm2
    divsd xmm3, xmm1
    movsd qword ptr [rsp+16], xmm3

    fld tbyte ptr [rip+.Lroundup]
    fadd qword ptr [rsp+16]
    fsub dword ptr [rip+.Lpow32]
    fld st(0)
    fmul st(0), st(1)
    fdivp st(2), st(0)
    fld st(1)
    fsub st(0), st(1)
    fld st(1)
    fadd st(0), st(2)
    faddp st(3), st(0)
    fdivrp st(2), st(0)
    fmul st(1), st(0)
    faddp st(1), st(0)
    fld tbyte ptr [rsp+48]
    fmulp st(1), st(0)
    jmp .Lreturn
.Lexception:
    fld st(0)
    faddp st(1), st(0)
.Lreturn:
    add rsp, 88
    ret
.size cbrtl, .-cbrtl

.section .rodata.cbrtl,"a",@progbits
.p2align 4
.Lroundup:
    .quad 0x8000000000000001
    .short 0x401f
.Lpow120:
    .long 0x7b800000
.Lfour:
    .long 0x40800000
.Lpow32:
    .long 0x4f800000
.section .note.GNU-stack,"",@progbits
