.section .text.strtold,"ax",@progbits
.hidden __velc_strtold80
.globl strtold, strtold_l
.type strtold,@function
strtold:
.cfi_startproc
    // The default textual hex plan returns ST0 directly from the shared stage.
.if {compat_early_overflow}
    sub rsp,56
.cfi_adjust_cfa_offset 56
    mov [rsp],rsi
    lea rdx,[rsp+8]
    call __velc_strtold80
    test edx,0x10000
    jnz .Ltext_hex80
    mov [rsp],rax
    mov [rsp+8],dx
    fld tbyte ptr [rsp]
    jmp .Ltext_return80
.Ltext_hex80:
    mov rsi,[rsp+8]
    mov edi,[rsp+16]
    mov edx,[rsp+20]
    mov r8d,[rsp+24]
    movzx ecx,byte ptr [rsp+28]
    or ecx,0x24000
    movzx r9d,byte ptr [rsp+40]
    call __velc_hexfloat
    mov rdi,[rsp]
    test rdi,rdi
    jz .Ltext_return80
    mov rax,[rsp+32]
    mov [rdi],rax
.Ltext_return80:
    add rsp,56
.cfi_adjust_cfa_offset -56
.else
    sub rsp,24
.cfi_adjust_cfa_offset 24
    call __velc_strtold80
    mov [rsp],rax
    mov [rsp+8],dx
    fld tbyte ptr [rsp]
    add rsp,24
.cfi_adjust_cfa_offset -24
.endif
    ret
.cfi_endproc
.size strtold, .-strtold
.section .text.strtold_l,"ax",@progbits
.type strtold_l,@function
strtold_l:
.cfi_startproc
    // Both supported built-in locale conventions have "." radix.
    jmp strtold
.cfi_endproc
.size strtold_l, .-strtold_l
.weak __strtold_l
.set __strtold_l,strtold_l
.section .note.GNU-stack,"",@progbits
.section .text.__velc_hex80_stage,"ax",@progbits
.hidden __velc_hex80_stage
.type __velc_hex80_stage,@function
__velc_hex80_stage:
.cfi_startproc
    sub rsp, 56
.cfi_adjust_cfa_offset 56
    mov [rsp+16], rdi
    mov [rsp+24], rsi
    xor eax, eax
    test edx, edx
    jz .Lhex_zero_bias
    movabs rax, 0x8000000000000000
.Lhex_zero_bias:
    mov [rsp+32], rax
    // The normal binary80 factor 2^-37 converts the exact integer
    // tail to the fixed-point value expected by the staged additions.
    movabs rax, 0x8000000000000000
    mov [rsp], rax
    mov word ptr [rsp+8], 16346
    // Make a contiguous copy of the bias. The scale integer remains
    // at rsp+48 while the sign/exponent word occupies rsp+40.
    mov [rsp+48], ecx
    mov [rsp+40], dx
    fild qword ptr [rsp+16]
    test r8b,r8b
    jz .Lhex_xsign
    fchs
.Lhex_xsign:
    fld tbyte ptr [rsp+32]
    faddp st(1),st(0)
    fild qword ptr [rsp+24]
    fld tbyte ptr [rsp]
    fmulp st(1),st(0)
    test r8b,r8b
    jz .Lhex_ysign
    fchs
.Lhex_ysign:
    faddp st(1),st(0)
    fld tbyte ptr [rsp+32]
    fsubp st(1),st(0)
    fstp tbyte ptr [rsp]
    xor eax,eax
    cmp qword ptr [rsp],0
    sete al
    mov [rsp+16],eax
    mov edi,[rsp+48]
    call scalbnl
    fstp tbyte ptr [rsp]
    mov rax,[rsp]
    movzx edx,word ptr [rsp+8]
    mov ecx,[rsp+16]
    shl ecx,16
    or edx,ecx
    add rsp,56
.cfi_adjust_cfa_offset -56
    ret
.cfi_endproc
.size __velc_hex80_stage, .-__velc_hex80_stage
.section .note.GNU-stack,"",@progbits
.section .text.__velc_dec80_stage,"ax",@progbits
.hidden __velc_dec80_stage
.type __velc_dec80_stage,@function
__velc_dec80_stage:
.cfi_startproc
    sub rsp, 56
.cfi_adjust_cfa_offset 56
    mov eax,[rdi+64]
    mov [rsp+32],eax
    mov eax,[rdi+68]
    mov [rsp+36],eax
    fld tbyte ptr [rdi+16]
    cmp qword ptr [rdi+48],0
    je .Ldec_ready_fraction
    fld tbyte ptr [rdi+48]
    faddp st(1),st(0)
    cmp dword ptr [rsp+36],2
    jb .Ldec_ready_fraction
    // Inspect integer-ness of the rounded tail without changing fenv.
    fstp tbyte ptr [rsp+16]
    mov rax,[rsp+16]
    movzx ecx,word ptr [rsp+24]
    and ecx,0x7fff
    fld tbyte ptr [rsp+16]
    test rax,rax
    jz .Ldec_increment_fraction
    sub ecx,16382
    jle .Ldec_ready_fraction
    cmp ecx,64
    jae .Ldec_increment_fraction
    shl rax,cl
    jnz .Ldec_ready_fraction
.Ldec_increment_fraction:
    fld1
    faddp st(1),st(0)
.Ldec_ready_fraction:
    fstp tbyte ptr [rsp+16]
    fld tbyte ptr [rdi]
    fld tbyte ptr [rdi+32]
    faddp st(1),st(0)
    fld tbyte ptr [rsp+16]
    faddp st(1),st(0)
    fld tbyte ptr [rdi+32]
    fsubp st(1),st(0)
    fstp tbyte ptr [rsp]
    movzx eax,word ptr [rsp+8]
    and eax,0x7fff
    cmp eax,16447
    jb .Ldec_range
    // The significand carried into the next exponent; exactly halve
    // this normal intermediate before the final long-double scaling.
    dec word ptr [rsp+8]
    cmp dword ptr [rsp+32],-16509
    jl .Ldec_extend_scale
    mov dword ptr [rsp+36],0
.Ldec_extend_scale:
    inc dword ptr [rsp+32]
.Ldec_range:
    xor ecx,ecx
    mov edi,[rsp+32]
    cmp edi,16320
    jg .Ldec_erange
    cmp dword ptr [rsp+36],0
    je .Ldec_scale
    cmp qword ptr [rsp+16],0
    je .Ldec_scale
.Ldec_erange:
    mov ecx,0x10000
.Ldec_scale:
    mov [rsp+40],ecx
    call scalbnl
    fstp tbyte ptr [rsp]
    mov rax,[rsp]
    movzx edx,word ptr [rsp+8]
    or edx,[rsp+40]
    add rsp,56
.cfi_adjust_cfa_offset -56
    ret
.cfi_endproc
.size __velc_dec80_stage, .-__velc_dec80_stage
.section .note.GNU-stack,"",@progbits
.section .text.wcstold,"ax",@progbits
.hidden __velc_wcstold80
.globl wcstold
.type wcstold,@function
wcstold:
.cfi_startproc
    sub rsp,24
.cfi_adjust_cfa_offset 24
    call __velc_wcstold80
    mov [rsp],rax
    mov [rsp+8],dx
    fld tbyte ptr [rsp]
    add rsp,24
.cfi_adjust_cfa_offset -24
    ret
.cfi_endproc
.size wcstold,.-wcstold
.section .note.GNU-stack,"",@progbits
.section .text.__velc_dec80_radix_seed,"ax",@progbits
.hidden __velc_dec80_radix_seed
.type __velc_dec80_radix_seed,@function
__velc_dec80_radix_seed:
.cfi_startproc
    sub rsp,40
.cfi_adjust_cfa_offset 40
    mov dword ptr [rsp],edi
    mov dword ptr [rsp+4],esi
    mov dword ptr [rsp+8],edx
    mov dword ptr [rsp+12],1000000000
    // Positive radix recurrence under the caller's own PC and RC. Each
    // multiply and add is independent; apply the result sign afterward.
    fild dword ptr [rsp]
    fimul dword ptr [rsp+12]
    fiadd dword ptr [rsp+4]
    fimul dword ptr [rsp+12]
    fiadd dword ptr [rsp+8]
    test cl,cl
    jz .Ldec80_seed_store
    fchs
.Ldec80_seed_store:
    fstp tbyte ptr [rsp+16]
    mov rax,[rsp+16]
    movzx edx,word ptr [rsp+24]
    add rsp,40
.cfi_adjust_cfa_offset -40
    ret
.cfi_endproc
.size __velc_dec80_radix_seed,.-__velc_dec80_radix_seed

.section .text.__velc_dec80_short,"ax",@progbits
.hidden __velc_dec80_short
.type __velc_dec80_short,@function
__velc_dec80_short:
.cfi_startproc
    sub rsp,40
.cfi_adjust_cfa_offset 40
    mov dword ptr [rsp],edi
    mov dword ptr [rsp+4],edx
    mov dword ptr [rsp+8],esi
    // In the shortcut, apply the signed multiply before any decimal
    // scale operation. Keep both actual rounding steps and their flags.
    fild dword ptr [rsp]
    fimul dword ptr [rsp+4]
    cmp ecx,1
    je .Ldec80_short_div
    cmp ecx,2
    jne .Ldec80_short_store
    fimul dword ptr [rsp+8]
    jmp .Ldec80_short_store
.Ldec80_short_div:
    fidiv dword ptr [rsp+8]
.Ldec80_short_store:
    fstp tbyte ptr [rsp+16]
    mov rax,[rsp+16]
    movzx edx,word ptr [rsp+24]
    add rsp,40
.cfi_adjust_cfa_offset -40
    ret
.cfi_endproc
.size __velc_dec80_short,.-__velc_dec80_short


.if {compat_early_overflow}
// Execute the admitted early range operation in the caller's x87
// control environment: (sign * operand) * operand, with LDBL_MAX
// for overflow or LDBL_MIN for underflow. Result80 is a
// 10-byte image in a 16-byte record, returned in RAX/RDX.
.section .text.__velc_dec80_early_overflow,"ax",@progbits
.hidden __velc_dec80_early_overflow
.type __velc_dec80_early_overflow,@function
__velc_dec80_early_overflow:
.cfi_startproc
    sub rsp,24
.cfi_adjust_cfa_offset 24
    mov dword ptr [rsp],edi
    fild dword ptr [rsp]
    fld tbyte ptr [rsi]
    fmul st(1),st(0)
    fmulp st(1),st(0)
    fstp tbyte ptr [rsp+8]
    mov rax,[rsp+8]
    movzx edx,word ptr [rsp+16]
    add rsp,24
.cfi_adjust_cfa_offset -24
    ret
.cfi_endproc
.size __velc_dec80_early_overflow,.-__velc_dec80_early_overflow
// Pre-bias split for admitted one-bit chop only. Native FPREM computes
// fmod(seed, 2), then ambient-PC subtraction produces seed - remainder.
// Both tbyte slots share Dec80Stage's compile-time checked layout.
.section .text.__velc_dec80_near_min_split,"ax",@progbits
.hidden __velc_dec80_near_min_split
.type __velc_dec80_near_min_split,@function
__velc_dec80_near_min_split:
.cfi_startproc
    fld1
    fadd st(0),st(0)
.Ldec_min_divisor_loaded:
    fld tbyte ptr [rdi]
.Ldec_min_rem:
    fprem
    fnstsw ax
    test ah,4
    jnz .Ldec_min_rem
    fstp tbyte ptr [rdi+16]
    fstp st(0)
    fld tbyte ptr [rdi]
    fld tbyte ptr [rdi+16]
    fsubp st(1),st(0)
    fstp tbyte ptr [rdi]
    ret
.cfi_endproc
.size __velc_dec80_near_min_split,.-__velc_dec80_near_min_split
// A checked small positive integer power of two from the exact chop.
// FILD is exact and the shared FPREM/subtract body preserves PC and RC.
.section .text.__velc_dec80_deeper_split,"ax",@progbits
.hidden __velc_dec80_deeper_split
.type __velc_dec80_deeper_split,@function
__velc_dec80_deeper_split:
.cfi_startproc
    mov qword ptr [rsp-8],rsi
    fild qword ptr [rsp-8]
    jmp .Ldec_min_divisor_loaded
.cfi_endproc
.size __velc_dec80_deeper_split,.-__velc_dec80_deeper_split
// Positive, verified 2^63 or 2^64 operand, transported as binary80.
.section .text.__velc_dec80_floor_split,"ax",@progbits
.hidden __velc_dec80_floor_split
.type __velc_dec80_floor_split,@function
__velc_dec80_floor_split:
.cfi_startproc
    fld tbyte ptr [rsi]
    jmp .Ldec_min_divisor_loaded
.cfi_endproc
.size __velc_dec80_floor_split,.-__velc_dec80_floor_split
.endif
