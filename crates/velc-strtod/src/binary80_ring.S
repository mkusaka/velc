// x86-64 binary80 final operations in musl decfloat order.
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

// musl hexfloat: first word, nine high-first nibble slots, digit count,
// sticky | precision << 8 | suppress-store << 16 | return-ST0 << 17, e2, negative.
.section .text.__velc_hexfloat,"ax",@progbits
.hidden __velc_hexfloat
.type __velc_hexfloat,@function
__velc_hexfloat:
.cfi_startproc
    sub rsp,72
.cfi_adjust_cfa_offset 72
    mov r10d,edi
    mov [rsp+32],r8d
    mov [rsp+60],ecx
    mov eax,1
    test r9b,r9b
    jz .Lrh_sign
    neg eax
.Lrh_sign:
    mov [rsp+36],eax
    fldz
    test edx,edx
    jz .Lrh_no_next
    fld1
    lea rdi,[rip+.Lrh_digits]
.Lrh_digit:
    mov rax,rsi
    shr rax,32
    and eax,15
    shl rsi,4
    fmul dword ptr [rip+.Lrh_sixteenth]
    fld st(0)
    fmul dword ptr [rdi+rax*4]
    faddp st(2),st(0)
    dec edx
    jnz .Lrh_digit
    test cl,1
    jz .Lrh_no_sticky
    fmul dword ptr [rip+.Lrh_half]
    faddp st(1),st(0)
    jmp .Lrh_no_next
.Lrh_no_sticky:
    fstp st(0)
.Lrh_no_next:
    movzx ecx,byte ptr [rsp+61]
    mov eax,16445
    mov esi,1074
    cmp ecx,53
    cmove eax,esi
    mov esi,149
    cmp ecx,24
    cmove eax,esi
    mov [rsp+64],eax
    cmp r8d,eax
    jg .Lrh_large
    neg eax
    sub eax,128
    cmp r8d,eax
    jl .Lrh_tiny
    test r10d,r10d
    js .Lrh_normalized
    fld dword ptr [rip+.Lrh_half]
    fxch st(1)
.Lrh_normalize:
    fcomi st(0),st(1)
    jb .Lrh_lower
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
    fstp st(1)
.Lrh_normalized:
    xor ecx,ecx
    mov eax,[rsp+32]
    add eax,[rsp+64]
    add eax,32
    cmovs eax,ecx
    movzx edx,byte ptr [rsp+61]
    cmp eax,edx
    cmovg eax,edx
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
    fldz
    fucomi st(0),st(1)
    fstp st(0)
    fstp tbyte ptr [rsp]
    jne .Lrh_scale
    call __errno_location
    mov dword ptr [rax],34
.Lrh_scale:
    mov edi,[rsp+32]
    call scalbnl
.Lrh_store:
    test byte ptr [rsp+62],2
    jnz .Lrh_return
    cmp byte ptr [rsp+62],0
    jne .Lrh_suppressed
    # As in musl, the end pointer is stored before an output cast that can deliver a pending exception.
    mov rax,[rsp+80]
    test rax,rax
    jz .Lrh_cast
    mov rdx,[rsp+88]
    mov [rax],rdx
.Lrh_cast:
    cmp byte ptr [rsp+61],24
    je .Lrh_float
    cmp byte ptr [rsp+61],53
    je .Lrh_double
    fstp tbyte ptr [rsp]
    mov rax,[rsp]
    movzx edx,word ptr [rsp+8]
    jmp .Lrh_return
.Lrh_suppressed:
    fstp st(0)
    xor eax,eax
    jmp .Lrh_narrow_return
.Lrh_float:
    fstp dword ptr [rsp]
    mov eax,[rsp]
    jmp .Lrh_narrow_return
.Lrh_double:
    fstp qword ptr [rsp]
    mov rax,[rsp]
.Lrh_narrow_return:
    xor edx,edx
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
    mov rsi,[rsp+48]
    fild dword ptr [rsp+36]
    fld tbyte ptr [rsi]
    fmul st(1),st(0)
    fmulp st(1),st(0)
    jmp .Lrh_store
.Lrh_return:
    add rsp,72
.cfi_adjust_cfa_offset -72
    ret
.cfi_endproc
.size __velc_hexfloat,.-__velc_hexfloat
.section .rodata.hexfloat,"a",@progbits
.p2align 2
.Lrh_sixteenth: .long 0x3d800000
.Lrh_half: .long 0x3f000000
.Lrh_one: .long 0x3f800000
.Lrh_digits:
.float 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15
.Lrh_max: .quad -1
.short 0x7ffe
.Lrh_min: .quad 0x8000000000000000
.short 1
.section .note.GNU-stack,"",@progbits
