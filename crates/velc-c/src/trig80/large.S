/* Private canonical large-input x87 bridge.
 * Derived from algorithm in musl v1.2.6 __rem_pio2l.c; SunSoft
 * notice (LICENSE-SUN) and 2008 Steven G. Kargl, David Schultz and Bruce
 * D. Evans. Not a public math entry point.
 * Test symbol observe_trial validates input chunks and tails to the owned
 * Rust Payne-Hanek reducer. It is not a reference-runtime fallback. */
.section .text.trig80,"ax",@progbits
.type .Lvelc_trial_rem_pio2l,@function
.Lvelc_trial_rem_pio2l:
    // Only the pinned large range. An operand without its integer bit needs no
    // look here: x87 makes the indefinite integer of it, which is no chunk, so
    // the reducer refuses it and .Lprivate_arithmetic gives the NaN.
    movzx eax,word ptr [rsp+16]
    and eax,0x7fff
    mov rcx,qword ptr [rsp+8]
    cmp eax,0x7ffe
    ja .Lprivate_domain
    shl eax,16
    shr rcx,48
    or eax,ecx
    cmp eax,0x4018c90e
    jbe .Lprivate_domain
    // Entry rsp%16=8; local scratch plus calls require aligned rsp.
    // 0/16 conversion scratch, 28 chopped CW, 30 saved CW,
    // 32 canonicalized ld, 48 result doubles, 64 source doubles,
    // 88 result pointer, 112 argument.
    sub rsp,104
    mov qword ptr [rsp+88],rdi
    fnstcw word ptr [rsp+30]
    fld tbyte ptr [rsp+112]
    fstp tbyte ptr [rsp+32]
    mov word ptr [rsp+40],0x4016
    movzx eax,word ptr [rsp+30]
    or eax,0xc00
    mov word ptr [rsp+28],ax
    fld tbyte ptr [rsp+32]
    fld st(0)
    fldcw word ptr [rsp+28]
    fistp dword ptr [rsp]
    fldcw word ptr [rsp+30]
    pxor xmm0,xmm0
    cvtsi2sd xmm0,dword ptr [rsp]
    movsd qword ptr [rsp],xmm0
    fsub qword ptr [rsp]
    movsd qword ptr [rsp+64],xmm0
    fld dword ptr [rip+.Lscale24]
    fmul st(1),st(0)
    fxch st(1)
    fld st(0)
    fldcw word ptr [rsp+28]
    fistp dword ptr [rsp]
    fldcw word ptr [rsp+30]
    pxor xmm0,xmm0
    cvtsi2sd xmm0,dword ptr [rsp]
    movsd qword ptr [rsp+16],xmm0
    fsub qword ptr [rsp+16]
    movsd qword ptr [rsp+72],xmm0
    fmulp st(1),st(0)
    fstp qword ptr [rsp+16]
    movsd xmm0,qword ptr [rsp+16]
    pxor xmm1,xmm1
    ucomisd xmm0,xmm1
    movsd qword ptr [rsp+80],xmm0
    mov ecx,3
    jp .Lreduce
    jne .Lreduce
    cmp dword ptr [rsp],1
    mov ecx,1
    sbb ecx,-1
.Lreduce:
    movzx edx,word ptr [rsp+120]
    and edx,0x7fff
    sub edx,0x4016
    lea rdi,[rsp+64]
    lea rsi,[rsp+48]
    mov r8d,2
    call {reduce}
    test eax,eax
    js .Lprivate_arithmetic
    // hi = ty[0] + ty[1]; lo = ty[1] - (hi - ty[0]).
    // Preserve store/pop order and all caller-selected rounding control.
    fld qword ptr [rsp+56]
    fld qword ptr [rsp+48]
    fld st(0)
    fadd st(0),st(2)
    fsubr st(1),st(0)
    fxch st(2)
    fsubrp st(1),st(0)
    mov rdi,qword ptr [rsp+88]
    test word ptr [rsp+120],0x8000
    jnz .Lnegative
    fxch st(1)
.Lsave:
    fstp tbyte ptr [rdi]
    fstp tbyte ptr [rdi+16]
    add rsp,104
    ret
.Lnegative:
    fxch st(1)
    fchs
    neg eax
    fstp tbyte ptr [rdi]
    fchs
    fstp tbyte ptr [rdi+16]
    add rsp,104
    ret
.Lprivate_arithmetic:
    // A rejected private chunk on an unsupported encoding must never
    // publish uninitialized results. For valid inputs the guarded
    // reducer's returned quotient is nonnegative.
    mov rdi,qword ptr [rsp+88]
    fld tbyte ptr [rsp+112]
    fsub st(0),st(0)
    fld st(0)
    fstp tbyte ptr [rdi]
    fstp tbyte ptr [rdi+16]
    xor eax,eax
    add rsp,104
    ret
.Lprivate_domain:
    mov eax,-3
    ret
.size .Lvelc_trial_rem_pio2l,.-.Lvelc_trial_rem_pio2l
.section .rodata.trig80,"a",@progbits
.align 4
.Lscale24:
    .long 0x4b800000
