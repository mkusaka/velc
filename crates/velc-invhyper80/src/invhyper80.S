.section .text.asinhl,"ax",@progbits
.p2align 4
.globl asinhl
.type asinhl,@function
asinhl:
    push rbx
    sub rsp, 64
    movzx ebx, word ptr [rsp+88]
    mov edi, ebx
    call {asinh_route}
    mov rdx, qword ptr [rsp+80]
    mov qword ptr [rsp+16], rdx
    mov edx, ebx
    and edx, 0x7fff
    mov word ptr [rsp+24], dx
    fld tbyte ptr [rsp+16]
    cmp eax, 3
    je .Lashuge
    cmp eax, 2
    je .Lasmid
    cmp eax, 1
    je .Lasnear
    fld st(0)
    fadd dword ptr [rip+.Lpow120]
    fstp tbyte ptr [rsp+48]
    jmp .Lasret
.Lashuge:
    fstp tbyte ptr [rsp]
    call logl
    fld tbyte ptr [rip+.Lln2]
    faddp st(1), st(0)
    jmp .Lasret
.Lasmid:
    fld st(0)
    fadd st(0),st(1)
    fstp tbyte ptr [rsp+32]
    fld st(0)
    fmul st(0),st(1)
    fxch st(1)
    fstp tbyte ptr [rsp+16]
    fld1
    faddp st(1),st(0)
    fstp tbyte ptr [rsp]
    call sqrtl
    fld tbyte ptr [rsp+16]
    faddp st(1),st(0)
    fld1
    fdivrp st(1),st(0)
    fld tbyte ptr [rsp+32]
    faddp st(1),st(0)
    fstp tbyte ptr [rsp]
    call logl
    jmp .Lasret
.Lasnear:
    fld st(0)
    fmul st(0),st(1)
    fxch st(1)
    fstp tbyte ptr [rsp+32]
    fld1
    fadd st(0),st(1)
    fxch st(1)
    fstp tbyte ptr [rsp+16]
    fstp tbyte ptr [rsp]
    call sqrtl
    fld1
    faddp st(1),st(0)
    fld tbyte ptr [rsp+16]
    fdivrp st(1),st(0)
    fld tbyte ptr [rsp+32]
    faddp st(1),st(0)
    fstp tbyte ptr [rsp]
    call log1pl
.Lasret:
    test ebx,0x8000
    jz 1f
    fchs
1:
    add rsp,64
    pop rbx
    ret
.size asinhl,.-asinhl

.section .text.atanhl,"ax",@progbits
.p2align 4
.globl atanhl
.type atanhl,@function
atanhl:
    push rbx
    sub rsp,48
    movzx ebx,word ptr [rsp+72]
    mov edi,ebx
    call {atanh_route}
    mov rdx,qword ptr [rsp+64]
    mov qword ptr [rsp+32],rdx
    mov edx,ebx
    and edx,0x7fff
    mov word ptr [rsp+40],dx
    fld tbyte ptr [rsp+32]
    cmp eax,3
    je .Latgeneral
    cmp eax,2
    je .Latmid
    cmp eax,1
    jne .Latret
    fst dword ptr [rsp+16]
    movss xmm0,dword ptr [rsp+16]
    movss dword ptr [rsp+20],xmm0
    jmp .Latret
.Latmid:
    fld st(0)
    fadd st(0),st(1)
    fld st(0)
    fmul st(0),st(2)
    fld1
    fsubrp st(3),st(0)
    fdivrp st(2),st(0)
    faddp st(1),st(0)
    jmp .Latlog
.Latgeneral:
    fld1
    fsub st(0),st(1)
    fdivp st(1),st(0)
    fadd st(0),st(0)
.Latlog:
    fstp tbyte ptr [rsp]
    call log1pl
    fmul dword ptr [rip+.Lhalf]
.Latret:
    test ebx,0x8000
    jz 1f
    fchs
1:
    add rsp,48
    pop rbx
    ret
.size atanhl,.-atanhl

.section .rodata
.p2align 4
.Lln2:
    .quad 0xb17217f7d1cf79ac
    .short 0x3ffe
.Lpow120:
    .long 0x7b800000
.Lhalf:
    .long 0x3f000000
.section .note.GNU-stack,"",@progbits

.section .text.acoshl,"ax",@progbits
.p2align 4
.globl acoshl
.type acoshl,@function
acoshl:
    sub rsp,88
    fld tbyte ptr [rsp+96]
    fld st(0)
    fstp tbyte ptr [rsp+16]
    movzx edi,word ptr [rsp+24]
    call {acosh_route}
    cmp eax,0
    je .Lacnear
    fstp st(0)
    cmp eax,1
    je .Lacmid
    cmp eax,3
    je .Lacinvalid
    mov rax,qword ptr [rsp+16]
    mov qword ptr [rsp],rax
    movzx eax,word ptr [rsp+24]
    mov word ptr [rsp+8],ax
    call logl
    fld tbyte ptr [rip+.Lln2]
    faddp st(1),st(0)
    jmp .Lacret
.Lacnear:
    fld1
    fsubp st(1),st(0)
    fld st(0)
    fmul st(0),st(1)
    fld st(1)
    fadd st(0),st(2)
    fxch st(2)
    fstp tbyte ptr [rsp+32]
    faddp st(1),st(0)
    fstp tbyte ptr [rsp]
    call sqrtl
    fld tbyte ptr [rsp+32]
    faddp st(1),st(0)
    fstp tbyte ptr [rsp]
    call log1pl
    jmp .Lacret
.Lacmid:
    fld tbyte ptr [rsp+16]
    fld st(0)
    fadd st(0),st(0)
    fstp tbyte ptr [rsp+32]
    fld st(0)
    fmulp st(1),st(0)
    fld1
    fsubp st(1),st(0)
    fstp tbyte ptr [rsp]
    call sqrtl
    fld tbyte ptr [rsp+16]
    faddp st(1),st(0)
    fld1
    fdivrp st(1),st(0)
    fld tbyte ptr [rsp+32]
    fsubrp st(1),st(0)
    fstp tbyte ptr [rsp]
    call logl
    jmp .Lacret
.Lacinvalid:
    fld tbyte ptr [rsp+16]
    fsub st(0),st(0)
    fdiv st(0),st(0)
.Lacret:
    add rsp,88
    ret
.size acoshl,.-acoshl
