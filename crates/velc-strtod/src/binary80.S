.section .text.strtold,"ax",@progbits
.hidden __velc_strtold80
.globl strtold, strtold_l
.type strtold,@function
strtold:
.cfi_startproc
    // SysV function entry RSP%16=8. Preserve space for a ten-byte
    // m80 operand, call the integer Rust result (RAX, RDX), load ST0.
    sub rsp, 24
.cfi_adjust_cfa_offset 24
    call __velc_strtold80
    mov [rsp], rax
    mov [rsp+8], dx
    fld tbyte ptr [rsp]
    add rsp, 24
.cfi_adjust_cfa_offset -24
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

// Run-only x86-64 binary80 final operations in musl decfloat order.
// (three base-1e9 cells, quarter marker | 4 if occupied, e2, negative).
.section .text.__velc_ring_round80,"ax",@progbits
.hidden __velc_ring_round80
.type __velc_ring_round80,@function
__velc_ring_round80:
.cfi_startproc
    sub rsp,104
.cfi_adjust_cfa_offset 104
    mov [rsp+64],edi
    mov [rsp+68],esi
    mov [rsp+72],edx
    mov dword ptr [rsp+76],1000000000
    mov [rsp+80],r8d
    mov [rsp+84],ecx
    mov [rsp+88],r9d
    fild dword ptr [rsp+64]
    fimul dword ptr [rsp+76]
    fiadd dword ptr [rsp+68]
    fimul dword ptr [rsp+76]
    fiadd dword ptr [rsp+72]
    test r9b,r9b
    jz .Lring_seed
    fchs
.Lring_seed:
    fstp tbyte ptr [rsp]
    xor eax,eax
    mov [rsp+16],rax
    mov [rsp+24],ax
    mov [rsp+32],rax
    mov [rsp+40],ax
    mov [rsp+92],eax
    mov eax,-16445
    sub eax,r8d
    jle .Lring_add_tail
    mov ecx,64
    cmp eax,ecx
    cmova eax,ecx
    mov [rsp+92],eax
    movabs rdx,0x8000000000000000
    mov [rsp+48],rdx
    mov [rsp+32],rdx
    lea ecx,[rax+16383]
    mov [rsp+56],cx
    add ecx,63
    shl r9d,15
    or ecx,r9d
    mov [rsp+40],cx
    fld tbyte ptr [rsp+48]
    fld tbyte ptr [rsp]
.Lring_mod:
    fprem
    fnstsw ax
    test ah,4
    jnz .Lring_mod
    fstp tbyte ptr [rsp+16]
    fstp st(0)
    fld tbyte ptr [rsp]
    fld tbyte ptr [rsp+16]
    fsubp st(1),st(0)
    fld tbyte ptr [rsp+32]
    faddp st(1),st(0)
    fstp tbyte ptr [rsp]
.Lring_add_tail:
    mov ecx,[rsp+84]
    test ecx,4
    jz .Lring_round
    and ecx,3
    test ecx,ecx
    jz .Lring_tail_integer
    mov eax,[rsp+88]
    shl eax,31
    lea rdx,[rip+.Lring_quarters]
    or eax,dword ptr [rdx+rcx*4]
    mov [rsp+48],eax
    fld tbyte ptr [rsp+16]
    fadd dword ptr [rsp+48]
    fstp tbyte ptr [rsp+16]
.Lring_tail_integer:
    cmp dword ptr [rsp+92],2
    jb .Lring_round
    fld1
    fld tbyte ptr [rsp+16]
.Lring_tail_mod:
    fprem
    fnstsw ax
    test ah,4
    jnz .Lring_tail_mod
    ftst
    fnstsw ax
    fstp st(0)
    fstp st(0)
    test ah,0x40
    jz .Lring_round
    fld tbyte ptr [rsp+16]
    fld1
    faddp st(1),st(0)
    fstp tbyte ptr [rsp+16]
.Lring_round:
    fld tbyte ptr [rsp]
    fld tbyte ptr [rsp+16]
    faddp st(1),st(0)
    fld tbyte ptr [rsp+32]
    fsubp st(1),st(0)
    fstp tbyte ptr [rsp]
    mov edi,[rsp+80]
    lea eax,[rdi+64]
    and eax,0x7fffffff
    cmp eax,16379
    jbe .Lring_scale
    movzx eax,word ptr [rsp+8]
    and eax,0x7fff
    cmp eax,16447
    jb .Lring_range
    dec word ptr [rsp+8]
    cmp edi,-16509
    jl .Lring_bump
    mov dword ptr [rsp+92],0
.Lring_bump:
    inc edi
    mov [rsp+80],edi
.Lring_range:
    cmp edi,16320
    jg .Lring_erange
    cmp dword ptr [rsp+92],0
    je .Lring_scale
    cmp qword ptr [rsp+16],0
    je .Lring_scale
.Lring_erange:
    call __errno_location
    mov dword ptr [rax],34
    mov edi,[rsp+80]
.Lring_scale:
    call scalbnl
    fstp tbyte ptr [rsp]
    mov rax,[rsp]
    movzx edx,word ptr [rsp+8]
    add rsp,104
.cfi_adjust_cfa_offset -104
    ret
.cfi_endproc
.size __velc_ring_round80,.-__velc_ring_round80
.section .rodata.ring_quarters,"a",@progbits
.p2align 2
.Lring_quarters:
.long 0,0x3e800000,0x3f000000,0x3f400000
.section .note.GNU-stack,"",@progbits

// Run-only x87 hexfloat operation order. first, following nibbles (low first),
// count, sticky, e2 before leading-bit normalization, negative.
.section .text.__velc_ring_hex80,"ax",@progbits
.hidden __velc_ring_hex80
.type __velc_ring_hex80,@function
__velc_ring_hex80:
.cfi_startproc
    sub rsp,72
.cfi_adjust_cfa_offset 72
    mov r10d,edi
    mov [rsp+32],r8d
    mov eax,1
    test r9b,r9b
    jz .Lrh_sign
    neg eax
.Lrh_sign:
    mov [rsp+36],eax
    fldz
    test edx,edx
    jz .Lrh_no_next
    fnstcw word ptr [rsp+56]
    test byte ptr [rsp+57],2
    jz .Lrh_seed
    fstp st(0)
    lea rax,[rsi+rsi]
    movzx ecx,cl
    or rax,rcx
    mov [rsp+40],rax
    fild qword ptr [rsp+40]
    fmul dword ptr [rip+.Lrh_frac_unit]
    jmp .Lrh_no_next
.Lrh_seed:
    fld1
.Lrh_digit:
    mov rax,rsi
    shr rax,32
    and eax,15
    shl rsi,4
    mov [rsp+40],eax
    fmul dword ptr [rip+.Lrh_sixteenth]
    fld st(0)
    fimul dword ptr [rsp+40]
    faddp st(2),st(0)
    dec edx
    jnz .Lrh_digit
    test ecx,ecx
    jz .Lrh_no_sticky
    fmul dword ptr [rip+.Lrh_half]
    faddp st(1),st(0)
    jmp .Lrh_no_next
.Lrh_no_sticky:
    fstp st(0)
.Lrh_no_next:
    cmp r8d,16445
    jg .Lrh_large
    cmp r8d,-16573
    jl .Lrh_tiny
    test r10d,r10d
    js .Lrh_normalized
.Lrh_normalize:
    fcom dword ptr [rip+.Lrh_half]
    fnstsw ax
    test ah,1
    jnz .Lrh_lower
    fld st(0)
    fsub dword ptr [rip+.Lrh_one]
    faddp st(1),st(0)
    lea r10d,[r10d+r10d+1]
    jmp .Lrh_decrement
.Lrh_lower:
    fadd st(0),st(0)
    add r10d,r10d
.Lrh_decrement:
    dec dword ptr [rsp+32]
    test r10d,r10d
    jns .Lrh_normalize
.Lrh_normalized:
    xor ecx,ecx
    mov eax,[rsp+32]
    add eax,16477
    cmovs eax,ecx
    cmp eax,32
    jae .Lrh_bias
    test r10b,1
    jnz .Lrh_bias
    ftst
    fnstsw word ptr [rsp+44]
    test byte ptr [rsp+45],0x40
    jnz .Lrh_bias
    or r10d,1
    fstp st(0)
    fldz
.Lrh_bias:
    xor ecx,ecx
    mov [rsp+16],rcx
    mov [rsp+24],cx
    cmp eax,64
    jge .Lrh_round
    mov ecx,16478
    sub ecx,eax
    shl r9d,15
    or ecx,r9d
    mov [rsp+24],cx
    movabs rax,0x8000000000000000
    mov [rsp+16],rax
.Lrh_round:
    mov [rsp+40],r10
    fild qword ptr [rsp+40]
    fimul dword ptr [rsp+36]
    fld tbyte ptr [rsp+16]
    faddp st(1),st(0)
    fxch st(1)
    fimul dword ptr [rsp+36]
    faddp st(1),st(0)
    fld tbyte ptr [rsp+16]
    fsubp st(1),st(0)
    fstp tbyte ptr [rsp]
    cmp qword ptr [rsp],0
    jnz .Lrh_scale
    call __errno_location
    mov dword ptr [rax],34
.Lrh_scale:
    mov edi,[rsp+32]
    call scalbnl
    fstp tbyte ptr [rsp]
    mov rax,[rsp]
    movzx edx,word ptr [rsp+8]
    jmp .Lrh_return
.Lrh_large:
    lea rsi,[rip+.Lrh_max]
    jmp .Lrh_early
.Lrh_tiny:
    lea rsi,[rip+.Lrh_min]
.Lrh_early:
    fstp st(0)
    mov [rsp+48],rsi
    call __errno_location
    mov dword ptr [rax],34
    mov edi,[rsp+36]
    mov rsi,[rsp+48]
    call __velc_dec80_early_overflow
.Lrh_return:
    add rsp,72
.cfi_adjust_cfa_offset -72
    ret
.cfi_endproc
.size __velc_ring_hex80,.-__velc_ring_hex80
.section .rodata.ring_hex80,"a",@progbits
.p2align 2
.Lrh_sixteenth: .long 0x3d800000
.Lrh_half: .long 0x3f000000
.Lrh_frac_unit: .long 0x2d000000
.Lrh_one: .long 0x3f800000
.Lrh_max: .quad -1
.short 0x7ffe
.Lrh_min: .quad 0x8000000000000000
.short 1
.section .note.GNU-stack,"",@progbits
