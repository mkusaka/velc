/* Native binary80 sine/cosine driver; scalar entry semantics follow
 * musl v1.2.6 sinl.c, cosl.c and sincosl.c. See LICENSE-SUN. */
.text
.macro pass2 src0,src1
    sub rsp,32
    mov rax,qword ptr [rsp+(\src0+32)]
    mov qword ptr [rsp],rax
    movzx eax,word ptr [rsp+(\src0+40)]
    mov qword ptr [rsp+8],rax
.if \src1 != -1
    mov rax,qword ptr [rsp+(\src1+32)]
    mov qword ptr [rsp+16],rax
    movzx eax,word ptr [rsp+(\src1+40)]
    mov qword ptr [rsp+24],rax
.else
    mov qword ptr [rsp+16],0
    mov qword ptr [rsp+24],0
.endif
.endm
.macro pass1 src0
    sub rsp,16
    mov rax,qword ptr [rsp+(\src0+16)]
    mov qword ptr [rsp],rax
    movzx eax,word ptr [rsp+(\src0+24)]
    mov qword ptr [rsp+8],rax
.endm
.macro batch name, kind
.section .text.\name,"ax",@progbits
.globl \name
.type \name,@function
\name:
    sub rsp,120
.if \kind == 2
    mov qword ptr [rsp+88],rdi
    mov qword ptr [rsp+96],rsi
.endif
    fld tbyte ptr [rsp+128]
    movzx eax,word ptr [rsp+136]
    and eax,0x7fff
    fld st(0)
    fstp tbyte ptr [rsp+48]
    mov word ptr [rsp+56],ax
    cmp eax,0x7fff
    je .Linvalid\@
    fstp st(0)
    fld tbyte ptr [rsp+48]
    fld qword ptr [rip+.Louter_pi4]
    fcomip st(0),st(1)
.if \kind != 1
    fstp st(0)
.endif
    jbe .Lreduction\@
.if \kind == 0 || \kind == 3
    cmp eax,0x3fdf
    jae .Ldirect\@
    fld tbyte ptr [rsp+128]
    test eax,eax
    jnz .Ltiny_nz\@
    fmul dword ptr [rip+.Ltiny]
    jmp .Lforced\@
.Ltiny_nz\@:
    fadd dword ptr [rip+.Lbig]
.Lforced\@:
    fstp tbyte ptr [rsp+64]
    fld tbyte ptr [rsp+128]
    jmp .Lret\@
.elseif \kind == 1
    cmp eax,0x3fbf
    jae .Ldirect\@
    fld1
    faddp st(1),st(0)
    jmp .Lret\@
.else
    cmp eax,0x3fbf
    jae .Ldirect\@
    test eax,eax
    jnz .Ltinypair\@
    fld tbyte ptr [rsp+128]
    fmul dword ptr [rip+.Ltiny]
    fstp tbyte ptr [rsp+64]
.Ltinypair\@:
    fld tbyte ptr [rsp+128]
    mov rdi,qword ptr [rsp+88]
    mov rsi,qword ptr [rsp+96]
    fld st(0)
    fstp tbyte ptr [rdi]
    fld1
    faddp st(1),st(0)
    fstp tbyte ptr [rsi]
    jmp .Lret\@
.endif
.Ldirect\@:
.if \kind == 1
    fstp tbyte ptr [rsp+48]
    pass2 48,-1
    call .Lvelc_owned_cos_kernel80
    add rsp,32
.else
    pass2 128,-1
    xor edi,edi
.if \kind == 3
    call .Lvelc_tan_kernel80
.else
    call .Lvelc_owned_sin_kernel80
.endif
    add rsp,32
.if \kind == 2
    mov rdi,qword ptr [rsp+88]
    fstp tbyte ptr [rdi]
    pass2 128,-1
    call .Lvelc_owned_cos_kernel80
    add rsp,32
    mov rsi,qword ptr [rsp+96]
    fstp tbyte ptr [rsi]
.endif
.endif
    jmp .Lret\@
.Lreduction\@:
.if \kind == 1
    fstp tbyte ptr [rsp+48]
.endif
    // The pinned medium cutoff is a 15-bit exponent plus top 16 mantissa
    // bits. A clear explicit integer bit outside the canonical domain has
    // no meaningful large reduction; return invalid x87 below.
    movzx eax,word ptr [rsp+56]
    shl eax,16
    movzx ecx,word ptr [rsp+54]
    or eax,ecx
    cmp eax,0x4018c90e
    jbe .Lmedium\@
    cmp qword ptr [rsp+48],0
    jns .Lraw_invalid\@
.if \kind == 1
    pass1 48
.else
    pass1 128
.endif
    lea rdi,[rsp+16]
    call .Lvelc_trial_rem_pio2l
    jmp .Lreduced\@
.Lmedium\@:
.if \kind == 1
    pass1 48
.else
    pass1 128
.endif
    lea rdi,[rsp+16]
    call .Lvelc_owned_rem_medium80
.Lreduced\@:
    add rsp,16
    mov edi,eax
.if \kind == 3
    call {odd}
.else
    call {quadrant}
.endif
    mov dword ptr [rsp+104],eax
.if \kind == 2
    pass2 0,16
    mov edi,1
    call .Lvelc_owned_sin_kernel80
    add rsp,32
    fstp tbyte ptr [rsp+32]
    pass2 0,16
    call .Lvelc_owned_cos_kernel80
    add rsp,32
    fld tbyte ptr [rsp+32]
    mov eax,dword ptr [rsp+104]
    mov rdi,qword ptr [rsp+88]
    mov rsi,qword ptr [rsp+96]
    cmp eax,1
    je .Lpair1\@
    cmp eax,2
    je .Lpair2\@
    cmp eax,3
    je .Lpair3\@
    fstp tbyte ptr [rdi]
    fstp tbyte ptr [rsi]
    jmp .Lret\@
.Lpair1\@:
    fxch st(1)
    fstp tbyte ptr [rdi]
    fchs
    fstp tbyte ptr [rsi]
    jmp .Lret\@
.Lpair2\@:
    fchs
    fstp tbyte ptr [rdi]
    fchs
    fstp tbyte ptr [rsi]
    jmp .Lret\@
.Lpair3\@:
    fxch st(1)
    fchs
    fstp tbyte ptr [rdi]
    fstp tbyte ptr [rsi]
    jmp .Lret\@
.elseif \kind == 3
    pass2 0,16
    mov edi,dword ptr [rsp+136]
    call .Lvelc_tan_kernel80
    add rsp,32
    jmp .Lret\@
.else
    pass2 0,16
    test eax,eax
    mov ecx,dword ptr [rsp+136]
    test ecx,1
.if \kind == 0
    jnz .Lusecos\@
.else
    jz .Lusecos\@
.endif
    mov edi,1
    call .Lvelc_owned_sin_kernel80
    jmp .Lscalar_sign\@
.Lusecos\@:
    call .Lvelc_owned_cos_kernel80
.Lscalar_sign\@:
    add rsp,32
    mov eax,dword ptr [rsp+104]
.if \kind == 0
    cmp eax,2
    jb .Lret\@
.else
    dec eax
    cmp eax,1
    ja .Lret\@
.endif
    fchs
    jmp .Lret\@
.endif
.Lraw_invalid\@:
    fld tbyte ptr [rsp+128]
.Linvalid\@:
    fld st(0)
    fsubrp st(1),st(0)
.if \kind == 2
    mov rdi,qword ptr [rsp+88]
    mov rsi,qword ptr [rsp+96]
    fld st(0)
    fstp tbyte ptr [rsi]
    fstp tbyte ptr [rdi]
.endif
.Lret\@:
    add rsp,120
    ret
.size \name,.-\name
.endm
batch sinl,0
batch cosl,1
batch sincosl,2
batch tanl,3
.section .rodata
.align 8
.Louter_pi4:
    .quad 0x3fe921fb54442d18
.Ltiny:
    .long 0x03800000
.Lbig:
    .long 0x7b800000
